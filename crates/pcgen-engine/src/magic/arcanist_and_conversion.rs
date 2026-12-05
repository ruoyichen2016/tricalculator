//! `PrepModel::ArcanistHybrid` (*Quick Study* + *Metamixing*) and
//! `SpontaneousConversionRule` (`SlotPoolKind::Restricted` blocking Domain /
//! Arcane School bonus slot conversion for Cleric *Cure/Inflict*, Druid
//! *Summon Nature's Ally*, Wizard *Greater Spell Specialization*, and
//! Skald *Spell Kenning*).

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{MetamagicAdjustment, TwoFloorMetamagic};
use pcgen_core::coords::LeaseId;
use pcgen_core::encounter_ledger::{AcquireLeaseRequest, EncounterLedger};
use pcgen_core::magic_track::{
    check_metamixing_legality, MagicTrackIR, SlotPoolKind, SpontaneousConversionRule,
};
use pcgen_core::mechanisms::{ActionEconomyCost, ActorId, MechanismId, PoolId, PoolResetCadence};
use pcgen_core::slot_algebra::PrepModel;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical `EncounterLedger` pool identifier for an Arcanist's Arcane Reservoir.
pub const ARCANE_RESERVOIR_POOL_ID: &str = "arcane_reservoir";

/// Canonical `EncounterLedger` timed-overlay kind for *Quick Study* prepared swaps.
pub const QUICK_STUDY_OVERLAY_KIND: &str = "arcanist_quick_study_swap";

/// Canonical `EncounterLedger` pool identifier for Skald *Spell Kenning* daily uses.
pub const SPELL_KENNING_POOL_ID: &str = "spell_kenning";

/// One distinct spell entry currently prepared on an `ArcanistHybrid` track.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArcanistPreparedEntry {
    pub spell: String,
    pub base_level: u32,
    #[serde(default)]
    pub prepared_metamagic: BTreeSet<String>,
    pub prepared_slot_level: u32,
}

impl ArcanistPreparedEntry {
    pub fn plain(spell: impl Into<String>, base_level: u32) -> Self {
        Self {
            spell: spell.into(),
            base_level,
            prepared_metamagic: BTreeSet::new(),
            prepared_slot_level: base_level,
        }
    }

    pub fn with_metamagic(
        spell: impl Into<String>,
        base_level: u32,
        prepared_metamagic: BTreeSet<String>,
        prepared_slot_level: u32,
    ) -> Self {
        Self {
            spell: spell.into(),
            base_level,
            prepared_metamagic,
            prepared_slot_level,
        }
    }
}

/// Live daily preparation & cast-slot state for a `PrepModel::ArcanistHybrid` track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcanistHybridDeck {
    pub track_key: String,
    pub prepared_distinct_table: BTreeMap<u32, u32>,
    pub cast_slots_table: BTreeMap<u32, u32>,
    #[serde(default)]
    pub bonus_cast_slots: BTreeMap<u32, u32>,
    #[serde(default)]
    pub prepared_distinct: BTreeMap<u32, Vec<ArcanistPreparedEntry>>,
    #[serde(default)]
    pub cast_slots_spent: BTreeMap<u32, u32>,
    /// Known spellbook spells (`spell_name -> base_level`) eligible for *Quick Study*.
    #[serde(default)]
    pub spellbook_known: BTreeMap<String, u32>,
    pub has_quick_study: bool,
    pub has_metamixing: bool,
    pub max_spell_level: u32,
}

impl ArcanistHybridDeck {
    /// Construct a fresh daily [`ArcanistHybridDeck`] from a lifted [`MagicTrackIR`].
    pub fn from_magic_track(ir: &MagicTrackIR, casting_ability_mod: i32) -> EngineResult<Self> {
        let PrepModel::ArcanistHybrid {
            prep_distinct_slots,
            cast_slots,
        } = &ir.prep_model
        else {
            return Err(EngineError::rule_failure(format!(
                "Magic track '{}' does not use PrepModel::ArcanistHybrid",
                ir.track_key
            )));
        };

        let mut bonus_cast_slots = BTreeMap::new();
        for (&level, &base) in cast_slots {
            if level > 0 && base > 0 && casting_ability_mod >= level as i32 {
                let bonus = 1 + (casting_ability_mod - level as i32) as u32 / 4;
                bonus_cast_slots.insert(level, bonus);
            }
        }

        Ok(Self {
            track_key: ir.track_key.clone(),
            prepared_distinct_table: prep_distinct_slots.clone(),
            cast_slots_table: cast_slots.clone(),
            bonus_cast_slots,
            prepared_distinct: BTreeMap::new(),
            cast_slots_spent: BTreeMap::new(),
            spellbook_known: BTreeMap::new(),
            has_quick_study: ir.supports_quick_study,
            has_metamixing: ir.supports_metamixing,
            max_spell_level: ir.max_spell_level,
        })
    }

    /// Total daily cast slots at `spell_level` (`cast_slots_table + bonus_cast_slots`).
    pub fn total_cast_slots(&self, spell_level: u32) -> u32 {
        let base = self
            .cast_slots_table
            .get(&spell_level)
            .copied()
            .unwrap_or(0);
        if base == 0 {
            return 0;
        }
        let bonus = if spell_level == 0 {
            0
        } else {
            self.bonus_cast_slots
                .get(&spell_level)
                .copied()
                .unwrap_or(0)
        };
        base.saturating_add(bonus)
    }

    /// Remaining unspent daily cast slots at `spell_level`.
    pub fn remaining_cast_slots(&self, spell_level: u32) -> u32 {
        let spent = self
            .cast_slots_spent
            .get(&spell_level)
            .copied()
            .unwrap_or(0);
        self.total_cast_slots(spell_level).saturating_sub(spent)
    }

    /// Register one distinct prepared entry in `prepared_distinct_table[entry.prepared_slot_level]`.
    pub fn prepare_distinct_entry(&mut self, entry: ArcanistPreparedEntry) -> EngineResult<()> {
        let level = entry.prepared_slot_level;
        let cap = self
            .prepared_distinct_table
            .get(&level)
            .copied()
            .unwrap_or(0);
        if cap == 0 {
            return Err(EngineError::rule_failure(format!(
                "No ArcanistHybrid prepared distinct capacity at spell level {level}"
            )));
        }
        let normalized_entry = ArcanistPreparedEntry {
            prepared_metamagic: entry
                .prepared_metamagic
                .into_iter()
                .map(|m| normalize_metamagic_key(&m))
                .collect(),
            ..entry
        };
        let bucket = self.prepared_distinct.entry(level).or_default();
        if bucket.iter().any(|existing| {
            let existing_norm: BTreeSet<String> = existing
                .prepared_metamagic
                .iter()
                .map(|m| normalize_metamagic_key(m))
                .collect();
            existing.spell.eq_ignore_ascii_case(&normalized_entry.spell)
                && existing_norm == normalized_entry.prepared_metamagic
        }) {
            return Err(EngineError::rule_failure(format!(
                "ArcanistHybrid spell '{}' with identical metamagic is already prepared at level {level}",
                normalized_entry.spell
            )));
        }
        if bucket.len() as u32 >= cap {
            return Err(EngineError::rule_failure(format!(
                "ArcanistHybrid prepared distinct table at level {level} is full ({cap}/{cap})"
            )));
        }
        bucket.push(normalized_entry);
        Ok(())
    }
}

/// Request to execute Arcanist *Quick Study* (-1 Arcane Reservoir, full-round action,
/// swapping 1 prepared distinct spell entry of matching level in [`EncounterLedger`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickStudyRequest {
    pub actor: ActorId,
    pub level: u32,
    pub remove_spell: String,
    pub add_spell: String,
}

/// Deterministic outcome of an Arcanist *Quick Study* swap recorded in [`EncounterLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickStudyOutcome {
    pub lease_id: LeaseId,
    pub level: u32,
    pub removed_spell: String,
    pub added_spell: String,
    pub action_cost: ActionEconomyCost,
    pub reservoir_spent: u32,
    pub reservoir_remaining: u32,
}

/// Request to cast a prepared distinct spell from an [`ArcanistHybridDeck`],
/// optionally applying spontaneous metamagic and/or toggling *Metamixing*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcanistCastRequest {
    pub actor: ActorId,
    pub prepared_slot_level: u32,
    pub spell: String,
    #[serde(default)]
    pub cast_metamagic: BTreeSet<String>,
    /// Per-feat metamagic cost adjustments (`feat_name -> MetamagicAdjustment`),
    /// evaluated jointly across `M_prep ∪ M_cast` via [`TwoFloorMetamagic`].
    #[serde(default)]
    pub metamagic_adjustments: BTreeMap<String, MetamagicAdjustment>,
    /// Spell-scoped metamagic reduction (e.g. *Magical Lineage* = 1).
    #[serde(default)]
    pub spell_metamagic_reduction: i32,
    /// Toggle *Metamixing* (-1 Arcane Reservoir, `|M_cast| == 1`, zero cast-time slowdown).
    #[serde(default)]
    pub use_metamixing: bool,
    pub base_casting_time: ActionEconomyCost,
}

/// Deterministic outcome of casting from an [`ArcanistHybridDeck`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcanistCastOutcome {
    pub spell: String,
    pub base_level: u32,
    pub combined_effective_slot_level: u32,
    pub prepared_metamagic: BTreeSet<String>,
    pub cast_metamagic: BTreeSet<String>,
    pub metamixing_used: bool,
    pub increases_casting_time: bool,
    pub effective_action_cost: ActionEconomyCost,
    pub cast_slot_consumed: bool,
    pub remaining_cast_slots_at_level: u32,
    pub reservoir_spent: u32,
    pub reservoir_remaining: u32,
}

fn normalize_metamagic_key(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

fn is_quicken_metamagic(normalized_name: &str) -> bool {
    matches!(normalized_name, "quicken" | "quicken spell")
}

/// Canonical tabletop spontaneous conversion categories supported by
/// [`SpontaneousConversionRule`] and [`SlotPoolKind::Restricted`] isolation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpontaneousConversionKind {
    /// Cleric spontaneous *Cure* (positive energy) or *Inflict* (negative energy).
    ClericCureInflict { positive_energy: bool },
    /// Druid spontaneous *Summon Nature's Ally*.
    DruidSummonNaturesAlly,
    /// Wizard *Greater Spell Specialization* converting a general slot into the chosen spell.
    WizardGreaterSpellSpecialization { specialized_spell: String },
    /// Skald *Spell Kenning* (spends 1 daily use + 1 General slot; Bard/Cleric/Sorcerer/Wizard list).
    SkaldSpellKenning { target_spell_list: String },
}

/// Request to execute a declarative [`SpontaneousConversionRule`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpontaneousConversionRequest {
    pub actor: ActorId,
    pub kind: SpontaneousConversionKind,
    pub source_pool: SlotPoolKind,
    pub slot_level: u32,
    pub target_spell: String,
    pub target_base_level: u32,
    #[serde(default)]
    pub metamagic_adjustments: Vec<MetamagicAdjustment>,
    #[serde(default)]
    pub spell_metamagic_reduction: i32,
    pub base_casting_time: ActionEconomyCost,
}

/// Deterministic outcome of a validated spontaneous spell conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpontaneousConversionOutcome {
    pub rule_id: String,
    pub target_spell: String,
    pub sacrificed_slot_level: u32,
    pub effective_target_level: u32,
    pub source_pool: SlotPoolKind,
    pub increases_casting_time: bool,
    pub effective_action_cost: ActionEconomyCost,
    pub daily_pool_spent: Option<(PoolId, u32)>,
}

/// Build the canonical [`SpontaneousConversionRule`] for Cleric *Cure* / *Inflict*.
pub fn cleric_spontaneous_conversion_rule(positive_energy: bool) -> SpontaneousConversionRule {
    if positive_energy {
        SpontaneousConversionRule::new(
            "cleric_spontaneous_cure",
            "Spontaneous Cure",
            "cure",
            SlotPoolKind::General,
        )
    } else {
        SpontaneousConversionRule::new(
            "cleric_spontaneous_inflict",
            "Spontaneous Inflict",
            "inflict",
            SlotPoolKind::General,
        )
    }
}

/// Build the canonical [`SpontaneousConversionRule`] for Druid *Summon Nature's Ally*.
pub fn druid_spontaneous_sna_rule() -> SpontaneousConversionRule {
    SpontaneousConversionRule::new(
        "druid_spontaneous_sna",
        "Spontaneous Summon Nature's Ally",
        "summon_natures_ally",
        SlotPoolKind::General,
    )
}

/// Build the canonical [`SpontaneousConversionRule`] for Wizard *Greater Spell Specialization*.
pub fn wizard_greater_spell_specialization_rule(
    specialized_spell: impl Into<String>,
) -> SpontaneousConversionRule {
    let spell = specialized_spell.into();
    SpontaneousConversionRule::new(
        "wizard_greater_spell_specialization",
        format!("Greater Spell Specialization ({spell})"),
        format!("spell:{}", spell.to_ascii_lowercase()),
        SlotPoolKind::General,
    )
}

/// Build the canonical [`SpontaneousConversionRule`] for Skald *Spell Kenning*.
pub fn skald_spell_kenning_rule() -> SpontaneousConversionRule {
    SpontaneousConversionRule::new(
        "skald_spell_kenning",
        "Spell Kenning",
        "spell_kenning",
        SlotPoolKind::General,
    )
}

/// Register an actor's Arcane Reservoir pool in [`EncounterLedger`] Table 2.
pub fn register_arcane_reservoir(ledger: &mut EncounterLedger, actor: ActorId, capacity: u32) {
    ledger.register_pool(
        actor,
        PoolId::new(ARCANE_RESERVOIR_POOL_ID),
        capacity,
        PoolResetCadence::Daily,
    );
}

/// Register a Skald's *Spell Kenning* daily pool in [`EncounterLedger`] Table 2
/// (`1/day` at level 5, `2/day` at level 11, `3/day` at level 17).
pub fn register_spell_kenning_pool(ledger: &mut EncounterLedger, actor: ActorId, skald_level: u32) {
    let capacity = if skald_level >= 17 {
        3
    } else if skald_level >= 11 {
        2
    } else if skald_level >= 5 {
        1
    } else {
        0
    };
    ledger.register_pool(
        actor,
        PoolId::new(SPELL_KENNING_POOL_ID),
        capacity,
        PoolResetCadence::Daily,
    );
}

fn pool_remaining(ledger: &EncounterLedger, actor: &ActorId, pool_id: &PoolId) -> u32 {
    let key = pcgen_core::encounter_ledger::PoolKey::new(actor.clone(), pool_id.clone());
    ledger.pools.get(&key).map(|s| s.remaining()).unwrap_or(0)
}

fn apply_spontaneous_metamagic_slowdown(base: ActionEconomyCost) -> ActionEconomyCost {
    match base {
        ActionEconomyCost::Standard | ActionEconomyCost::Move | ActionEconomyCost::Free => {
            ActionEconomyCost::FullRound
        }
        other => other,
    }
}

impl Engine {
    /// Execute Arcanist *Quick Study*: spend 1 Arcane Reservoir point as a full-round
    /// action to swap 1 prepared distinct spell entry of matching level, recording the
    /// swap in [`EncounterLedger`] Table 5 (`timed_overlays`).
    pub fn arcanist_quick_study(
        &self,
        deck: &mut ArcanistHybridDeck,
        ledger: &mut EncounterLedger,
        req: &QuickStudyRequest,
    ) -> EngineResult<QuickStudyOutcome> {
        if !deck.has_quick_study {
            return Err(EngineError::rule_failure(
                "Quick Study exploit is not acquired on this ArcanistHybrid track",
            ));
        }
        let known_level = deck
            .spellbook_known
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&req.add_spell))
            .map(|(name, lvl)| (name.clone(), *lvl))
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "Quick Study target spell '{}' is not in the Arcanist's spellbook",
                    req.add_spell
                ))
            })?;
        if known_level.1 != req.level {
            return Err(EngineError::rule_failure(format!(
                "Quick Study requires matching spell level: '{}' is level {}, not level {}",
                known_level.0, known_level.1, req.level
            )));
        }

        let bucket = deck.prepared_distinct.get(&req.level).ok_or_else(|| {
            EngineError::rule_failure(format!(
                "No prepared distinct spells at level {} to swap via Quick Study",
                req.level
            ))
        })?;
        let remove_idx = bucket
            .iter()
            .position(|entry| entry.spell.eq_ignore_ascii_case(&req.remove_spell))
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "Prepared spell '{}' is not currently prepared at level {}",
                    req.remove_spell, req.level
                ))
            })?;
        if bucket
            .iter()
            .any(|entry| entry.spell.eq_ignore_ascii_case(&known_level.0))
        {
            return Err(EngineError::rule_failure(format!(
                "Spell '{}' is already prepared at level {}",
                known_level.0, req.level
            )));
        }

        let pool_id = PoolId::new(ARCANE_RESERVOIR_POOL_ID);
        ledger
            .spend_pool(&req.actor, &pool_id, 1, false)
            .map_err(|err| EngineError::rule_failure(err.to_string()))?;

        let removed_name = bucket[remove_idx].spell.clone();
        let (lease_id, _evicted) = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: req.actor.clone(),
                mechanism_id: MechanismId::new("arcanist:quick_study"),
                overlay_kind: QUICK_STUDY_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![
                    format!("level:{}", req.level),
                    format!("remove:{removed_name}"),
                    format!("add:{}", known_level.0),
                ],
                duration_rounds: 14_400,
                action_cost: ActionEconomyCost::FullRound,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(|err| EngineError::rule_failure(err.to_string()))?;

        if let Some(entries) = deck.prepared_distinct.get_mut(&req.level) {
            entries[remove_idx] = ArcanistPreparedEntry::plain(known_level.0.clone(), req.level);
        }

        Ok(QuickStudyOutcome {
            lease_id,
            level: req.level,
            removed_spell: removed_name,
            added_spell: known_level.0,
            action_cost: ActionEconomyCost::FullRound,
            reservoir_spent: 1,
            reservoir_remaining: pool_remaining(ledger, &req.actor, &pool_id),
        })
    }

    /// Cast a prepared distinct spell from an [`ArcanistHybridDeck`], enforcing:
    /// - Baseline (`!use_metamixing`): `M_prep.is_empty() || M_cast.is_empty()`, with
    ///   spontaneous casting-time slowdown whenever `!M_cast.is_empty()`;
    /// - Toggled *Metamixing* (`use_metamixing`): spends 1 Arcane Reservoir point,
    ///   requires `|M_cast| == 1` and `M_prep ∩ M_cast == empty`, permits
    ///   `M_prep != empty && M_cast != empty` with ZERO casting-time slowdown, and
    ///   checks combined two-floor effective slot level against `cast_slots_table`!
    pub fn arcanist_cast_spell(
        &self,
        draft: &CharacterDraft,
        deck: &mut ArcanistHybridDeck,
        ledger: &mut EncounterLedger,
        req: &ArcanistCastRequest,
    ) -> EngineResult<ArcanistCastOutcome> {
        let entry = deck
            .prepared_distinct
            .get(&req.prepared_slot_level)
            .and_then(|bucket| {
                bucket
                    .iter()
                    .find(|e| e.spell.eq_ignore_ascii_case(&req.spell))
            })
            .cloned()
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "Spell '{}' is not currently prepared at level {} on ArcanistHybrid track '{}'",
                    req.spell, req.prepared_slot_level, deck.track_key
                ))
            })?;

        let norm_prep: BTreeSet<String> = entry
            .prepared_metamagic
            .iter()
            .map(|m| normalize_metamagic_key(m))
            .collect();
        let norm_cast: BTreeSet<String> = req
            .cast_metamagic
            .iter()
            .map(|m| normalize_metamagic_key(m))
            .collect();
        if norm_cast.iter().any(String::is_empty) {
            return Err(EngineError::invalid_input(
                "Cast metamagic feat labels must not be empty",
            ));
        }

        if req.use_metamixing {
            if !deck.has_metamixing {
                return Err(EngineError::rule_failure(
                    "Metamixing exploit is not acquired on this ArcanistHybrid track",
                ));
            }
            if norm_cast.len() != 1 {
                return Err(EngineError::rule_failure(format!(
                    "Metamixing applies exactly 1 spontaneous metamagic feat at cast time (got {})",
                    norm_cast.len()
                )));
            }
        }
        let legality = check_metamixing_legality(
            &norm_prep,
            &norm_cast,
            req.use_metamixing && deck.has_metamixing,
        );
        if !legality.legal {
            return Err(EngineError::rule_failure(legality.reason.unwrap_or_else(
                || "Illegal ArcanistHybrid metamagic combination".to_string(),
            )));
        }

        if !req.use_metamixing && norm_cast.iter().any(|m| is_quicken_metamagic(m)) {
            return Err(EngineError::rule_failure(
                "Quicken Spell cannot be applied spontaneously without Metamixing",
            ));
        }

        let combined_feats: BTreeSet<String> = norm_prep.union(&norm_cast).cloned().collect();
        let mut adjustments = Vec::with_capacity(combined_feats.len());
        for feat_name in &combined_feats {
            let adj = req
                .metamagic_adjustments
                .iter()
                .find(|(k, _)| normalize_metamagic_key(k) == *feat_name)
                .map(|(_, v)| *v)
                .ok_or_else(|| {
                    EngineError::missing_evidence(format!(
                        "Missing MetamagicAdjustment for '{feat_name}'"
                    ))
                })?;
            adjustments.push(adj);
        }

        let two_floor = TwoFloorMetamagic::new(adjustments, req.spell_metamagic_reduction, 0);
        let combined_level = two_floor.effective_slot_level(entry.base_level as i32) as u32;
        if combined_level > deck.max_spell_level {
            return Err(EngineError::rule_failure(format!(
                "Combined metamagic slot level {combined_level} exceeds track max spell level {}",
                deck.max_spell_level
            )));
        }

        let unlimited_cantrip = combined_level == 0 && self.as_core().cantrips_are_unlimited(draft);
        if unlimited_cantrip {
            if deck.total_cast_slots(0) == 0 {
                return Err(EngineError::rule_failure(
                    "ArcanistHybrid track has no 0-level cantrip access",
                ));
            }
        } else if deck.remaining_cast_slots(combined_level) == 0 {
            return Err(EngineError::rule_failure(format!(
                "No remaining ArcanistHybrid cast slots at combined effective level {combined_level}"
            )));
        }

        let pool_id = PoolId::new(ARCANE_RESERVOIR_POOL_ID);
        let reservoir_spent = if req.use_metamixing {
            ledger
                .spend_pool(&req.actor, &pool_id, 1, false)
                .map_err(|err| EngineError::rule_failure(err.to_string()))?;
            1
        } else {
            0
        };

        let cast_slot_consumed = !unlimited_cantrip;
        if cast_slot_consumed {
            let spent = deck.cast_slots_spent.entry(combined_level).or_insert(0);
            *spent = spent.saturating_add(1);
        }

        let has_quicken = combined_feats.iter().any(|m| is_quicken_metamagic(m));
        let effective_action_cost = if has_quicken {
            ActionEconomyCost::Swift
        } else if legality.increases_casting_time {
            apply_spontaneous_metamagic_slowdown(req.base_casting_time)
        } else {
            req.base_casting_time
        };

        Ok(ArcanistCastOutcome {
            spell: entry.spell,
            base_level: entry.base_level,
            combined_effective_slot_level: combined_level,
            prepared_metamagic: entry.prepared_metamagic,
            cast_metamagic: req.cast_metamagic.clone(),
            metamixing_used: req.use_metamixing,
            increases_casting_time: legality.increases_casting_time,
            effective_action_cost,
            cast_slot_consumed,
            remaining_cast_slots_at_level: deck.remaining_cast_slots(combined_level),
            reservoir_spent,
            reservoir_remaining: pool_remaining(ledger, &req.actor, &pool_id),
        })
    }

    /// Evaluate and settle a declarative [`SpontaneousConversionRule`] across
    /// Cleric *Cure/Inflict*, Druid *Summon Nature's Ally*, Wizard
    /// *Greater Spell Specialization*, and Skald *Spell Kenning*, strictly blocking
    /// [`SlotPoolKind::Restricted`] bonus slots (Domain / Specialist Arcane School).
    pub fn resolve_spontaneous_conversion(
        &self,
        ledger: &mut EncounterLedger,
        req: &SpontaneousConversionRequest,
    ) -> EngineResult<SpontaneousConversionOutcome> {
        let two_floor = TwoFloorMetamagic::new(
            req.metamagic_adjustments.clone(),
            req.spell_metamagic_reduction,
            0,
        );
        let effective_target_level =
            two_floor.effective_slot_level(req.target_base_level as i32) as u32;

        let rule = match &req.kind {
            SpontaneousConversionKind::ClericCureInflict { positive_energy } => {
                let wanted_prefix = if *positive_energy { "cure" } else { "inflict" };
                if !req
                    .target_spell
                    .to_ascii_lowercase()
                    .contains(wanted_prefix)
                {
                    return Err(EngineError::rule_failure(format!(
                        "Spontaneous conversion target '{}' does not match Cleric {wanted_prefix} polarity",
                        req.target_spell
                    )));
                }
                cleric_spontaneous_conversion_rule(*positive_energy)
            }
            SpontaneousConversionKind::DruidSummonNaturesAlly => {
                if !req
                    .target_spell
                    .to_ascii_lowercase()
                    .contains("summon nature")
                {
                    return Err(EngineError::rule_failure(format!(
                        "Druid spontaneous conversion requires a Summon Nature's Ally spell (got '{}')",
                        req.target_spell
                    )));
                }
                druid_spontaneous_sna_rule()
            }
            SpontaneousConversionKind::WizardGreaterSpellSpecialization { specialized_spell } => {
                if !req.target_spell.eq_ignore_ascii_case(specialized_spell) {
                    return Err(EngineError::rule_failure(format!(
                        "Greater Spell Specialization only converts into '{}', not '{}'",
                        specialized_spell, req.target_spell
                    )));
                }
                wizard_greater_spell_specialization_rule(specialized_spell)
            }
            SpontaneousConversionKind::SkaldSpellKenning { target_spell_list } => {
                let allowed_list = ["bard", "cleric", "sorcerer", "wizard"]
                    .iter()
                    .any(|list| target_spell_list.eq_ignore_ascii_case(list));
                if !allowed_list {
                    return Err(EngineError::rule_failure(format!(
                        "Skald Spell Kenning only accesses Bard, Cleric, or Sorcerer/Wizard spells (got '{target_spell_list}')"
                    )));
                }
                skald_spell_kenning_rule()
            }
        };

        if !rule.can_convert(req.source_pool, req.slot_level, effective_target_level) {
            if req.source_pool == SlotPoolKind::Restricted {
                return Err(EngineError::rule_failure(format!(
                    "{}: restricted Domain/Arcane School bonus slots cannot be spontaneously converted",
                    rule.label
                )));
            }
            return Err(EngineError::rule_failure(format!(
                "{}: sacrificed level-{} slot cannot fund effective level-{} spell '{}'",
                rule.label, req.slot_level, effective_target_level, req.target_spell
            )));
        }

        let mut daily_pool_spent = None;
        if matches!(
            req.kind,
            SpontaneousConversionKind::SkaldSpellKenning { .. }
        ) {
            let kenning_pool = PoolId::new(SPELL_KENNING_POOL_ID);
            ledger
                .spend_pool(&req.actor, &kenning_pool, 1, false)
                .map_err(|err| EngineError::rule_failure(err.to_string()))?;
            daily_pool_spent = Some((kenning_pool, 1));
        }

        let has_metamagic = !req.metamagic_adjustments.is_empty();
        let is_spell_kenning = matches!(
            req.kind,
            SpontaneousConversionKind::SkaldSpellKenning { .. }
        );
        let increases_casting_time = has_metamagic || is_spell_kenning;
        let effective_action_cost = if is_spell_kenning || has_metamagic {
            apply_spontaneous_metamagic_slowdown(req.base_casting_time)
        } else {
            req.base_casting_time
        };

        Ok(SpontaneousConversionOutcome {
            rule_id: rule.id,
            target_spell: req.target_spell.clone(),
            sacrificed_slot_level: req.slot_level,
            effective_target_level,
            source_pool: req.source_pool,
            increases_casting_time,
            effective_action_cost,
            daily_pool_spent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::coords::{LensId, SlotPath};
    use pcgen_core::rule_lens::RuleLens;
    use pcgen_core::slot_algebra::{MagicPowerSource, MagicTrackSpec};
    use pcgen_core::CompiledRulePack;

    fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>, ctx: &str) -> T {
        match res {
            Ok(v) => v,
            Err(err) => panic!("{ctx}: {err}"),
        }
    }

    fn build_pf1_engine_and_arcanist_deck() -> (Engine, CharacterDraft, ArcanistHybridDeck) {
        let mut pack = CompiledRulePack::default();
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
        pack.default_lens_id = Some(LensId::new("pf1_core"));

        let spec = MagicTrackSpec::new(
            "arcanist",
            MagicPowerSource::Arcane,
            PrepModel::ArcanistHybrid {
                prep_distinct_slots: BTreeMap::from([(0, 4), (1, 3), (2, 2), (3, 1)]),
                cast_slots: BTreeMap::from([(0, 4), (1, 4), (2, 3), (3, 2)]),
            },
            "INT",
            "Wizard",
            9,
        );
        let mut ir = MagicTrackIR::from_spec(SlotPath::new("features.arcanist.magic"), &spec);
        ir.supports_quick_study = true;
        ir.supports_metamixing = true;

        let mut deck = must_ok(
            ArcanistHybridDeck::from_magic_track(&ir, 4),
            "build arcanist deck",
        );
        deck.spellbook_known.insert("Magic Missile".to_string(), 1);
        deck.spellbook_known.insert("Grease".to_string(), 1);
        deck.spellbook_known.insert("Shield".to_string(), 1);
        deck.spellbook_known.insert("Fireball".to_string(), 3);
        deck.spellbook_known.insert("Glitterdust".to_string(), 2);
        deck.spellbook_known.insert("Detect Magic".to_string(), 0);

        let draft = CharacterDraft {
            active_lens_id: Some(LensId::new("pf1_core")),
            ..Default::default()
        };

        (Engine::new(pack), draft, deck)
    }

    #[test]
    fn arcanist_quick_study_swaps_matching_level_in_encounter_ledger() {
        let (engine, _draft, mut deck) = build_pf1_engine_and_arcanist_deck();
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Magic Missile", 1)),
            "prep magic missile",
        );
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Shield", 1)),
            "prep shield",
        );

        let actor = ActorId::new("self");
        let mut ledger = EncounterLedger::new();
        register_arcane_reservoir(&mut ledger, actor.clone(), 5);

        // Mismatched spell level (swapping level 1 for level 2 Glitterdust) MUST fail!
        let bad_level = engine.arcanist_quick_study(
            &mut deck,
            &mut ledger,
            &QuickStudyRequest {
                actor: actor.clone(),
                level: 1,
                remove_spell: "Shield".to_string(),
                add_spell: "Glitterdust".to_string(),
            },
        );
        assert!(bad_level.is_err());

        // Valid matching-level swap: Shield (L1) -> Grease (L1) costs 1 Reservoir + FullRound.
        let out = must_ok(
            engine.arcanist_quick_study(
                &mut deck,
                &mut ledger,
                &QuickStudyRequest {
                    actor: actor.clone(),
                    level: 1,
                    remove_spell: "Shield".to_string(),
                    add_spell: "Grease".to_string(),
                },
            ),
            "quick study swap",
        );
        assert_eq!(out.action_cost, ActionEconomyCost::FullRound);
        assert_eq!(out.reservoir_spent, 1);
        assert_eq!(out.reservoir_remaining, 4);
        assert_eq!(out.removed_spell, "Shield");
        assert_eq!(out.added_spell, "Grease");

        // Verify EncounterLedger recorded the swap under the returned monotonic LeaseId.
        let lease = match ledger.timed_overlays.get(&out.lease_id) {
            Some(l) => l,
            None => panic!("expected Quick Study swap lease in EncounterLedger"),
        };
        assert_eq!(lease.overlay_kind, QUICK_STUDY_OVERLAY_KIND);
        assert_eq!(lease.action_cost, ActionEconomyCost::FullRound);

        // Verify deck prepared list now contains Grease instead of Shield.
        let lvl1_names: Vec<&str> = deck
            .prepared_distinct
            .get(&1)
            .map(|b| b.iter().map(|e| e.spell.as_str()).collect())
            .unwrap_or_default();
        assert_eq!(lvl1_names, vec!["Magic Missile", "Grease"]);
    }

    #[test]
    fn arcanist_metamixing_laws_enforce_baseline_vs_toggled_reservoir_and_two_floor_slots() {
        let (engine, draft, mut deck) = build_pf1_engine_and_arcanist_deck();
        // Prepare Empowered Magic Missile (base 1 + Empower +2 = prepared slot level 3).
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::with_metamagic(
                "Magic Missile",
                1,
                BTreeSet::from(["empower".to_string()]),
                3,
            )),
            "prep empowered magic missile",
        );
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Grease", 1)),
            "prep plain grease",
        );
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Detect Magic", 0)),
            "prep cantrip",
        );

        let actor = ActorId::new("self");
        let mut ledger = EncounterLedger::new();
        register_arcane_reservoir(&mut ledger, actor.clone(), 4);

        let meta_costs = BTreeMap::from([
            ("empower".to_string(), MetamagicAdjustment::new(2, 0, 1)),
            ("silent".to_string(), MetamagicAdjustment::new(1, 0, 1)),
            ("still".to_string(), MetamagicAdjustment::new(1, 0, 1)),
        ]);

        // 1. Baseline without Metamixing: M_prep != empty && M_cast != empty MUST fail!
        let denied = engine.arcanist_cast_spell(
            &draft,
            &mut deck,
            &mut ledger,
            &ArcanistCastRequest {
                actor: actor.clone(),
                prepared_slot_level: 3,
                spell: "Magic Missile".to_string(),
                cast_metamagic: BTreeSet::from(["silent".to_string()]),
                metamagic_adjustments: meta_costs.clone(),
                spell_metamagic_reduction: 0,
                use_metamixing: false,
                base_casting_time: ActionEconomyCost::Standard,
            },
        );
        assert!(denied.is_err());

        // 2. Baseline spontaneous metamagic (M_prep == empty, !M_cast.is_empty()):
        // legal, incurs casting-time slowdown (Standard -> FullRound), spends 0 Reservoir.
        let slow = must_ok(
            engine.arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor: actor.clone(),
                    prepared_slot_level: 1,
                    spell: "Grease".to_string(),
                    cast_metamagic: BTreeSet::from(["silent".to_string()]),
                    metamagic_adjustments: meta_costs.clone(),
                    spell_metamagic_reduction: 0,
                    use_metamixing: false,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "baseline spontaneous silent grease",
        );
        assert!(slow.increases_casting_time);
        assert_eq!(slow.effective_action_cost, ActionEconomyCost::FullRound);
        assert_eq!(slow.combined_effective_slot_level, 2);
        assert_eq!(slow.reservoir_spent, 0);

        // 3. Toggled Metamixing with |M_cast| == 2 MUST fail!
        let too_many = engine.arcanist_cast_spell(
            &draft,
            &mut deck,
            &mut ledger,
            &ArcanistCastRequest {
                actor: actor.clone(),
                prepared_slot_level: 3,
                spell: "Magic Missile".to_string(),
                cast_metamagic: BTreeSet::from(["silent".to_string(), "still".to_string()]),
                metamagic_adjustments: meta_costs.clone(),
                spell_metamagic_reduction: 1,
                use_metamixing: true,
                base_casting_time: ActionEconomyCost::Standard,
            },
        );
        assert!(too_many.is_err());

        // 4. Toggled Metamixing with overlapping feat (M_prep ∩ M_cast != empty) MUST fail!
        let overlap = engine.arcanist_cast_spell(
            &draft,
            &mut deck,
            &mut ledger,
            &ArcanistCastRequest {
                actor: actor.clone(),
                prepared_slot_level: 3,
                spell: "Magic Missile".to_string(),
                cast_metamagic: BTreeSet::from(["empower".to_string()]),
                metamagic_adjustments: meta_costs.clone(),
                spell_metamagic_reduction: 1,
                use_metamixing: true,
                base_casting_time: ActionEconomyCost::Standard,
            },
        );
        assert!(overlap.is_err());

        // 5. Toggled Metamixing: M_prep={empower}, M_cast={silent} (|M_cast|==1, disjoint)
        // with Magical Lineage (-1 spell reduction): 1 + max(0, (2 + 1) - 1) = 3!
        // Spends 1 Reservoir, ZERO casting-time slowdown, checks L3 cast slots!
        let mixed = must_ok(
            engine.arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor: actor.clone(),
                    prepared_slot_level: 3,
                    spell: "Magic Missile".to_string(),
                    cast_metamagic: BTreeSet::from(["silent".to_string()]),
                    metamagic_adjustments: meta_costs,
                    spell_metamagic_reduction: 1,
                    use_metamixing: true,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "metamixing empower + silent with magical lineage",
        );
        assert!(mixed.metamixing_used);
        assert!(!mixed.increases_casting_time);
        assert_eq!(mixed.effective_action_cost, ActionEconomyCost::Standard);
        assert_eq!(mixed.combined_effective_slot_level, 3);
        assert_eq!(mixed.reservoir_spent, 1);
        assert_eq!(mixed.reservoir_remaining, 3);
        assert!(mixed.cast_slot_consumed);

        // 6. PF1 cantrip cast consumes 0 cast slots!
        let cantrip = must_ok(
            engine.arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor: actor.clone(),
                    prepared_slot_level: 0,
                    spell: "Detect Magic".to_string(),
                    cast_metamagic: BTreeSet::new(),
                    metamagic_adjustments: BTreeMap::new(),
                    spell_metamagic_reduction: 0,
                    use_metamixing: false,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "pf1 arcanist cantrip",
        );
        assert!(!cantrip.cast_slot_consumed);
        assert_eq!(cantrip.remaining_cast_slots_at_level, 4);
    }

    #[test]
    fn arcanist_case_insensitive_prep_and_canonical_quicken_spell() {
        let (engine, draft, mut deck) = build_pf1_engine_and_arcanist_deck();
        let actor = ActorId::new("self");
        let mut ledger = EncounterLedger::new();
        register_arcane_reservoir(&mut ledger, actor.clone(), 4);

        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::with_metamagic(
                "Magic Missile",
                1,
                BTreeSet::from(["empower".to_string()]),
                3,
            )),
            "prepare empowered magic missile",
        );
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::plain("Grease", 1)),
            "prepare plain grease",
        );

        // Case-insensitive + whitespace-trimmed duplicate in prepare_distinct_entry rejected!
        let mut dup_deck = deck.clone();
        dup_deck.prepared_distinct_table.insert(3, 5);
        assert!(dup_deck
            .prepare_distinct_entry(ArcanistPreparedEntry::with_metamagic(
                "Magic Missile",
                1,
                BTreeSet::from([" Empower ".to_string()]),
                3,
            ))
            .is_err());

        // Canonical "Quicken Spell" rejected without Metamixing, and resolves as Swift WITH Metamixing!
        let quicken_costs = BTreeMap::from([(
            "Quicken Spell".to_string(),
            MetamagicAdjustment::new(4, 0, 1),
        )]);
        deck.max_spell_level = 5;
        deck.prepared_distinct_table.insert(5, 2);
        deck.cast_slots_table.insert(5, 2);
        assert!(engine
            .arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor: actor.clone(),
                    prepared_slot_level: 1,
                    spell: "Grease".to_string(),
                    cast_metamagic: BTreeSet::from(["Quicken Spell".to_string()]),
                    metamagic_adjustments: quicken_costs.clone(),
                    spell_metamagic_reduction: 0,
                    use_metamixing: false,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            )
            .is_err());

        let quickened = must_ok(
            engine.arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor: actor.clone(),
                    prepared_slot_level: 1,
                    spell: "Grease".to_string(),
                    cast_metamagic: BTreeSet::from(["Quicken Spell".to_string()]),
                    metamagic_adjustments: quicken_costs.clone(),
                    spell_metamagic_reduction: 0,
                    use_metamixing: true,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "metamixing canonical Quicken Spell",
        );
        assert_eq!(quickened.effective_action_cost, ActionEconomyCost::Swift);
        assert_eq!(quickened.combined_effective_slot_level, 5);
        assert!(!quickened.increases_casting_time);

        // Prepared canonical "Quicken Spell" (in M_prep, !use_metamixing) also resolves as Swift!
        must_ok(
            deck.prepare_distinct_entry(ArcanistPreparedEntry::with_metamagic(
                "Shield",
                1,
                BTreeSet::from(["Quicken Spell".to_string()]),
                5,
            )),
            "prepare quickened shield",
        );
        let prep_quickened = must_ok(
            engine.arcanist_cast_spell(
                &draft,
                &mut deck,
                &mut ledger,
                &ArcanistCastRequest {
                    actor,
                    prepared_slot_level: 5,
                    spell: "Shield".to_string(),
                    cast_metamagic: BTreeSet::new(),
                    metamagic_adjustments: quicken_costs,
                    spell_metamagic_reduction: 0,
                    use_metamixing: false,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "prepared canonical Quicken Spell",
        );
        assert_eq!(
            prep_quickened.effective_action_cost,
            ActionEconomyCost::Swift
        );
        assert_eq!(prep_quickened.combined_effective_slot_level, 5);
        assert!(!prep_quickened.increases_casting_time);
    }

    #[test]
    fn spontaneous_conversion_blocks_restricted_slots_and_covers_all_four_classes() {
        let (engine, _draft, _deck) = build_pf1_engine_and_arcanist_deck();
        let actor = ActorId::new("self");
        let mut ledger = EncounterLedger::new();
        register_spell_kenning_pool(&mut ledger, actor.clone(), 5);

        // 1. Cleric Cure: General succeeds, Restricted (Domain bonus slot) BLOCKED!
        let cleric_ok = must_ok(
            engine.resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::ClericCureInflict {
                        positive_energy: true,
                    },
                    source_pool: SlotPoolKind::General,
                    slot_level: 2,
                    target_spell: "Cure Moderate Wounds".to_string(),
                    target_base_level: 2,
                    metamagic_adjustments: Vec::new(),
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "cleric general cure",
        );
        assert_eq!(cleric_ok.rule_id, "cleric_spontaneous_cure");
        assert!(!cleric_ok.increases_casting_time);

        let cleric_domain_blocked = engine.resolve_spontaneous_conversion(
            &mut ledger,
            &SpontaneousConversionRequest {
                actor: actor.clone(),
                kind: SpontaneousConversionKind::ClericCureInflict {
                    positive_energy: true,
                },
                source_pool: SlotPoolKind::Restricted,
                slot_level: 2,
                target_spell: "Cure Moderate Wounds".to_string(),
                target_base_level: 2,
                metamagic_adjustments: Vec::new(),
                spell_metamagic_reduction: 0,
                base_casting_time: ActionEconomyCost::Standard,
            },
        );
        assert!(cleric_domain_blocked.is_err());

        // 2. Druid Summon Nature's Ally: General succeeds, Restricted blocked!
        let druid_ok = must_ok(
            engine.resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::DruidSummonNaturesAlly,
                    source_pool: SlotPoolKind::General,
                    slot_level: 3,
                    target_spell: "Summon Nature's Ally III".to_string(),
                    target_base_level: 3,
                    metamagic_adjustments: Vec::new(),
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::FullRound,
                },
            ),
            "druid general SNA",
        );
        assert_eq!(druid_ok.rule_id, "druid_spontaneous_sna");
        assert!(engine
            .resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::DruidSummonNaturesAlly,
                    source_pool: SlotPoolKind::Restricted,
                    slot_level: 3,
                    target_spell: "Summon Nature's Ally III".to_string(),
                    target_base_level: 3,
                    metamagic_adjustments: Vec::new(),
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::FullRound,
                },
            )
            .is_err());

        // 3. Wizard Greater Spell Specialization: General succeeds, Restricted (Arcane School slot) BLOCKED!
        let wiz_ok = must_ok(
            engine.resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::WizardGreaterSpellSpecialization {
                        specialized_spell: "Fireball".to_string(),
                    },
                    source_pool: SlotPoolKind::General,
                    slot_level: 5,
                    target_spell: "Fireball".to_string(),
                    target_base_level: 3,
                    metamagic_adjustments: vec![MetamagicAdjustment::new(2, 0, 1)],
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "wizard greater spell specialization empowered fireball",
        );
        assert_eq!(wiz_ok.effective_target_level, 5);
        assert!(wiz_ok.increases_casting_time);
        assert!(engine
            .resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::WizardGreaterSpellSpecialization {
                        specialized_spell: "Fireball".to_string(),
                    },
                    source_pool: SlotPoolKind::Restricted,
                    slot_level: 5,
                    target_spell: "Fireball".to_string(),
                    target_base_level: 3,
                    metamagic_adjustments: Vec::new(),
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            )
            .is_err());

        // 4. Skald Spell Kenning: spends 1/day pool, full-round action, blocks Restricted & Druid list!
        let skald_ok = must_ok(
            engine.resolve_spontaneous_conversion(
                &mut ledger,
                &SpontaneousConversionRequest {
                    actor: actor.clone(),
                    kind: SpontaneousConversionKind::SkaldSpellKenning {
                        target_spell_list: "Cleric".to_string(),
                    },
                    source_pool: SlotPoolKind::General,
                    slot_level: 2,
                    target_spell: "Lesser Restoration".to_string(),
                    target_base_level: 2,
                    metamagic_adjustments: Vec::new(),
                    spell_metamagic_reduction: 0,
                    base_casting_time: ActionEconomyCost::Standard,
                },
            ),
            "skald spell kenning cleric spell",
        );
        assert_eq!(skald_ok.effective_action_cost, ActionEconomyCost::FullRound);
        assert_eq!(
            skald_ok.daily_pool_spent,
            Some((PoolId::new(SPELL_KENNING_POOL_ID), 1))
        );

        // Second Spell Kenning use at Skald 5 (1/day cap) MUST fail!
        let skald_exhausted = engine.resolve_spontaneous_conversion(
            &mut ledger,
            &SpontaneousConversionRequest {
                actor,
                kind: SpontaneousConversionKind::SkaldSpellKenning {
                    target_spell_list: "Wizard".to_string(),
                },
                source_pool: SlotPoolKind::General,
                slot_level: 2,
                target_spell: "Glitterdust".to_string(),
                target_base_level: 2,
                metamagic_adjustments: Vec::new(),
                spell_metamagic_reduction: 0,
                base_casting_time: ActionEconomyCost::Standard,
            },
        );
        assert!(skald_exhausted.is_err());
    }
}
