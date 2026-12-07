use super::types::{
    ClockInstanceKey, ConcurrencyCapKey, ConcurrencyOccupant, EncounterLedger, LedgerError,
    PoolKey, PoolState,
};
use crate::coords::LeaseId;
use crate::mechanisms::{
    ActorId, ConcurrencyGroupId, ConcurrencySlot, PoolId, PoolResetCadence, ReplacePolicy,
};
use std::collections::BTreeSet;

impl EncounterLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocate the next strictly increasing monotonic [`LeaseId`].
    pub fn allocate_lease_id(&mut self) -> Result<LeaseId, LedgerError> {
        let current = self.clock.next_lease_id;
        let next = current
            .next()
            .ok_or_else(|| LedgerError::Overflow("LeaseId counter overflow".to_string()))?;
        self.clock.next_lease_id = next;
        Ok(current)
    }

    /// Configure the concurrency capacity for `(actor, group)` (e.g. `2` for Second Judgment,
    /// `3` for Third Judgment or high-level Brawler *Martial Flexibility*).
    pub fn set_concurrency_cap(&mut self, actor: ActorId, group: ConcurrencyGroupId, cap: u32) {
        self.concurrency_caps
            .insert(ConcurrencyCapKey::new(actor, group), cap);
    }

    /// Effective concurrency capacity for `(actor, group)`, defaulting to `1`.
    pub fn concurrency_cap(&self, actor: &ActorId, group: &ConcurrencyGroupId) -> u32 {
        let key = ConcurrencyCapKey::new(actor.clone(), group.clone());
        self.concurrency_caps.get(&key).copied().unwrap_or(1)
    }

    /// Return all active occupants currently consuming weight in `(actor, group)`.
    pub fn group_occupants(
        &self,
        actor: &ActorId,
        group: &ConcurrencyGroupId,
    ) -> Vec<ConcurrencyOccupant> {
        let mut occupants = Vec::new();
        for (key, state) in &self.sustained_clocks {
            if &key.actor == actor && state.active {
                if let Some(slot) = &state.concurrency {
                    if &slot.group == group {
                        occupants.push(ConcurrencyOccupant {
                            occupant_id: format!("clock:{}", key.clock_id),
                            label: state.display_name.clone(),
                            weight: slot.weight,
                            mechanism_id: state.mechanism_id.clone(),
                        });
                    }
                }
            }
        }
        for (lease_id, lease) in &self.timed_overlays {
            if &lease.actor == actor && lease.expires_round > self.clock.round {
                if let Some(slot) = &lease.concurrency {
                    if &slot.group == group {
                        let choice_label = if lease.granted_choices.is_empty() {
                            lease.overlay_kind.clone()
                        } else {
                            format!(
                                "{} [{}]",
                                lease.overlay_kind,
                                lease.granted_choices.join(" -> ")
                            )
                        };
                        occupants.push(ConcurrencyOccupant {
                            occupant_id: format!("lease:{}", lease_id.as_u64()),
                            label: choice_label,
                            weight: slot.weight,
                            mechanism_id: lease.mechanism_id.clone(),
                        });
                    }
                }
            }
        }
        occupants
    }

    /// Total occupied weight in `(actor, group)`.
    pub fn group_occupancy(&self, actor: &ActorId, group: &ConcurrencyGroupId) -> u32 {
        self.group_occupants(actor, group)
            .iter()
            .fold(0u32, |acc, item| acc.saturating_add(item.weight))
    }

    /// Register or initialize a resource pool in Table 2.
    pub fn register_pool(
        &mut self,
        actor: ActorId,
        pool_id: PoolId,
        capacity: u32,
        cadence: PoolResetCadence,
    ) {
        let key = PoolKey::new(actor, pool_id);
        self.pools
            .entry(key)
            .and_modify(|existing| {
                existing.capacity = capacity;
                existing.cadence = cadence;
            })
            .or_insert_with(|| PoolState::new(capacity, cadence));
    }

    /// Spend `amount` from `(actor, pool_id)` with optional clamping to remaining charges.
    pub fn spend_pool(
        &mut self,
        actor: &ActorId,
        pool_id: &PoolId,
        amount: u32,
        clamp_to_remaining: bool,
    ) -> Result<u32, LedgerError> {
        let key = PoolKey::new(actor.clone(), pool_id.clone());
        let state = self
            .pools
            .get_mut(&key)
            .ok_or_else(|| LedgerError::InsufficientPool {
                pool_id: pool_id.clone(),
                remaining: 0,
                requested: amount,
            })?;
        let remaining = state.remaining();
        let actual_spend = if clamp_to_remaining {
            amount.min(remaining)
        } else {
            amount
        };
        if actual_spend > remaining {
            return Err(LedgerError::InsufficientPool {
                pool_id: pool_id.clone(),
                remaining,
                requested: amount,
            });
        }
        state.spent = state
            .spent
            .checked_add(actual_spend)
            .ok_or_else(|| LedgerError::Overflow("pool spent counter overflow".to_string()))?;
        Ok(actual_spend)
    }

    /// Reset all pools matching `cadence`, and clear daily choice locks on `Daily`.
    pub fn reset_cadence(&mut self, cadence: PoolResetCadence) {
        for state in self.pools.values_mut() {
            if state.cadence == cadence {
                state.spent = 0;
            }
        }
        if cadence == PoolResetCadence::Daily {
            self.daily_choice_locks.clear();
        }
    }

    /// Resolve concurrency displacement for `slot`, returning evicted occupant IDs.
    pub(super) fn resolve_concurrency(
        &mut self,
        actor: &ActorId,
        slot: &ConcurrencySlot,
        evict_ids: &[String],
    ) -> Result<Vec<String>, LedgerError> {
        let cap = self.concurrency_cap(actor, &slot.group);
        let occupants = self.group_occupants(actor, &slot.group);
        let occupied = occupants
            .iter()
            .fold(0u32, |acc, item| acc.saturating_add(item.weight));
        let needed_total = occupied.saturating_add(slot.weight);
        if needed_total <= cap {
            return Ok(Vec::new());
        }

        // Radio auto-replace rule: cap == 1 && weight == 1 replaces the sole occupant automatically.
        if cap == 1 && slot.weight == 1 && occupants.len() == 1 {
            let target_id = occupants[0].occupant_id.clone();
            self.evict_occupant(actor, &slot.group, &target_id, slot.on_replace)?;
            return Ok(vec![target_id]);
        }

        // Multi-slot group (cap >= 2) or non-radio overflow requires explicit eviction selection.
        let required_to_free = needed_total.saturating_sub(cap);
        let mut freed = 0u32;
        let mut unique_evicts = BTreeSet::new();
        for target_id in evict_ids {
            if !unique_evicts.insert(target_id.clone()) {
                continue;
            }
            let Some(occ) = occupants.iter().find(|o| &o.occupant_id == target_id) else {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: slot.group.clone(),
                    target: target_id.clone(),
                });
            };
            freed = freed.saturating_add(occ.weight);
        }

        if freed < required_to_free {
            return Err(LedgerError::ConcurrencyEvictionRequired {
                group: slot.group.clone(),
                occupied,
                capacity: cap,
                needed_weight: required_to_free,
            });
        }

        let mut evicted = Vec::new();
        for target_id in unique_evicts {
            self.evict_occupant(actor, &slot.group, &target_id, slot.on_replace)?;
            evicted.push(target_id);
        }
        Ok(evicted)
    }

    pub(super) fn evict_occupant(
        &mut self,
        actor: &ActorId,
        group: &ConcurrencyGroupId,
        occupant_id: &str,
        policy: ReplacePolicy,
    ) -> Result<(), LedgerError> {
        if let Some(clock_id) = occupant_id.strip_prefix("clock:") {
            let key = ClockInstanceKey::new(actor.clone(), clock_id.to_string());
            let Some(clock_state) = self.sustained_clocks.get_mut(&key) else {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: group.clone(),
                    target: occupant_id.to_string(),
                });
            };
            let cease_payload = match policy {
                ReplacePolicy::SkipLinger => {
                    clock_state.active = false;
                    clock_state.lingering_until_round = None;
                    None
                }
                ReplacePolicy::NormalCease => {
                    let linger_until = if clock_state.linger_rounds > 0 {
                        Some(
                            self.clock
                                .round
                                .checked_add(u64::from(clock_state.linger_rounds))
                                .ok_or_else(|| {
                                    LedgerError::Overflow("linger round overflow".to_string())
                                })?,
                        )
                    } else {
                        None
                    };
                    clock_state.active = false;
                    clock_state.lingering_until_round = linger_until;
                    Some((
                        clock_state.on_cease_conditions.clone(),
                        clock_state.display_name.clone(),
                    ))
                }
            };
            if let Some((cease_conditions, source_name)) = cease_payload {
                for cond in cease_conditions {
                    self.apply_condition(
                        actor.clone(),
                        format!("cease:{clock_id}:{cond}"),
                        cond,
                        source_name.clone(),
                        None,
                    )?;
                }
            }
            return Ok(());
        }
        if let Some(raw_lease) = occupant_id.strip_prefix("lease:") {
            let parsed =
                raw_lease
                    .parse::<u64>()
                    .map_err(|_| LedgerError::InvalidEvictionTarget {
                        group: group.clone(),
                        target: occupant_id.to_string(),
                    })?;
            let lease_id = LeaseId::new(parsed);
            if self.timed_overlays.remove(&lease_id).is_none() {
                return Err(LedgerError::InvalidEvictionTarget {
                    group: group.clone(),
                    target: occupant_id.to_string(),
                });
            }
            return Ok(());
        }
        Err(LedgerError::InvalidEvictionTarget {
            group: group.clone(),
            target: occupant_id.to_string(),
        })
    }
}
