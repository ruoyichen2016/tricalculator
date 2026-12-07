use super::types::{
    ActiveCondition, ConditionSuppressionMask, EncounterLedger, LedgerError, SECONDS_PER_ROUND,
};
use crate::mechanisms::{ActorId, ConditionId};
use std::collections::BTreeSet;

impl EncounterLedger {
    /// Apply a condition instance to `actor` in Table 8.
    pub fn apply_condition(
        &mut self,
        actor: ActorId,
        instance_id: String,
        condition: ConditionId,
        source: String,
        duration_rounds: Option<u32>,
    ) -> Result<(), LedgerError> {
        let expires_round =
            match duration_rounds {
                Some(dur) => Some(self.clock.round.checked_add(u64::from(dur)).ok_or_else(
                    || LedgerError::Overflow("condition expiry overflow".to_string()),
                )?),
                None => None,
            };
        let state = self.conditions.entry(actor).or_default();
        state
            .active_conditions
            .retain(|existing| existing.instance_id != instance_id);
        state.active_conditions.push(ActiveCondition {
            instance_id,
            condition,
            source,
            applied_round: self.clock.round,
            expires_round,
        });
        Ok(())
    }

    /// Remove all condition instances matching `condition` from `actor`.
    pub fn remove_condition(&mut self, actor: &ActorId, condition: &ConditionId) -> usize {
        let Some(state) = self.conditions.get_mut(actor) else {
            return 0;
        };
        let before = state.active_conditions.len();
        state
            .active_conditions
            .retain(|entry| &entry.condition != condition);
        before - state.active_conditions.len()
    }

    /// Add a non-destructive condition suppression mask (*Unbreakable Heart*, *Remove Fear*, *Death Ward*).
    pub fn add_suppression_mask(
        &mut self,
        actor: ActorId,
        mask_id: String,
        suppressed_conditions: BTreeSet<ConditionId>,
        source: String,
        duration_rounds: Option<u32>,
    ) -> Result<(), LedgerError> {
        let expires_round =
            match duration_rounds {
                Some(dur) => Some(self.clock.round.checked_add(u64::from(dur)).ok_or_else(
                    || LedgerError::Overflow("suppression mask expiry overflow".to_string()),
                )?),
                None => None,
            };
        let state = self.conditions.entry(actor).or_default();
        state
            .suppression_masks
            .retain(|existing| existing.mask_id != mask_id);
        state.suppression_masks.push(ConditionSuppressionMask {
            mask_id,
            suppressed_conditions,
            source,
            applied_round: self.clock.round,
            expires_round,
        });
        Ok(())
    }

    /// True if `condition` is currently covered by at least one non-expired suppression mask.
    pub fn is_condition_suppressed(&self, actor: &ActorId, condition: &ConditionId) -> bool {
        let Some(state) = self.conditions.get(actor) else {
            return false;
        };
        state.suppression_masks.iter().any(|mask| {
            let alive = mask.expires_round.is_none_or(|exp| exp > self.clock.round);
            alive && mask.suppressed_conditions.contains(condition)
        })
    }

    /// Return all non-expired, non-suppressed conditions currently affecting `actor`.
    pub fn effective_conditions(&self, actor: &ActorId) -> Vec<&ActiveCondition> {
        let Some(state) = self.conditions.get(actor) else {
            return Vec::new();
        };
        state
            .active_conditions
            .iter()
            .filter(|entry| {
                let alive = entry.expires_round.is_none_or(|exp| exp > self.clock.round);
                alive && !self.is_condition_suppressed(actor, &entry.condition)
            })
            .collect()
    }

    /// True if `actor` currently suffers the effective (unsuppressed) `condition`.
    pub fn has_effective_condition(&self, actor: &ActorId, condition: &ConditionId) -> bool {
        self.effective_conditions(actor)
            .iter()
            .any(|entry| &entry.condition == condition)
    }

    /// Advance the encounter clock by `rounds` (defaulting to 6 seconds per round),
    /// expiring elapsed clocks, linger states, marks, overlays, conditions, and masks.
    pub fn advance_rounds(&mut self, rounds: u64) -> Result<(), LedgerError> {
        let added_secs = rounds
            .checked_mul(SECONDS_PER_ROUND)
            .ok_or_else(|| LedgerError::Overflow("round seconds overflow".to_string()))?;
        self.clock.round = self
            .clock
            .round
            .checked_add(rounds)
            .ok_or_else(|| LedgerError::Overflow("round counter overflow".to_string()))?;
        self.clock.elapsed_seconds = self
            .clock
            .elapsed_seconds
            .checked_add(added_secs)
            .ok_or_else(|| LedgerError::Overflow("elapsed seconds overflow".to_string()))?;
        self.prune_expired();
        Ok(())
    }

    /// Advance raw elapsed seconds (e.g. out-of-combat rest or travel) without adding rounds,
    /// pruning elapsed lockouts.
    pub fn advance_seconds(&mut self, seconds: u64) -> Result<(), LedgerError> {
        self.clock.elapsed_seconds = self
            .clock
            .elapsed_seconds
            .checked_add(seconds)
            .ok_or_else(|| LedgerError::Overflow("elapsed seconds overflow".to_string()))?;
        self.cooldown_lockouts
            .retain(|_, lockout| lockout.expires_seconds > self.clock.elapsed_seconds);
        Ok(())
    }

    fn prune_expired(&mut self) {
        let now_round = self.clock.round;
        let now_secs = self.clock.elapsed_seconds;

        for clock in self.sustained_clocks.values_mut() {
            if clock.active && clock.expires_round.is_some_and(|exp| exp <= now_round) {
                clock.active = false;
            }
            if clock
                .lingering_until_round
                .is_some_and(|exp| exp <= now_round)
            {
                clock.lingering_until_round = None;
            }
        }
        self.relational_marks
            .retain(|_, mark| mark.active && mark.expires_round.is_none_or(|exp| exp > now_round));
        self.timed_overlays
            .retain(|_, lease| lease.expires_round > now_round);
        self.cooldown_lockouts
            .retain(|_, lockout| lockout.expires_seconds > now_secs);
        for state in self.conditions.values_mut() {
            state
                .active_conditions
                .retain(|c| c.expires_round.is_none_or(|exp| exp > now_round));
            state
                .suppression_masks
                .retain(|m| m.expires_round.is_none_or(|exp| exp > now_round));
            state.temp_hp_pools.retain(|_, pool| {
                pool.remaining > 0 && pool.expires_round.is_none_or(|e| e > now_round)
            });
        }
    }
}
