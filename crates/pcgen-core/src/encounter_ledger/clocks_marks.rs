use super::types::{
    ApplyMarkRequest, ClockInstanceKey, CooldownLockout, EncounterLedger, LedgerError, LockoutKey,
    RelationalMarkKey, RelationalMarkState, StartClockRequest, SustainedClockState,
    SECONDS_PER_HOUR,
};
use crate::mechanisms::{ActorId, ConditionId};

impl EncounterLedger {
    /// Start a sustained clock in Table 3, enforcing concurrency slot rules.
    pub fn start_clock(&mut self, req: StartClockRequest) -> Result<Vec<String>, LedgerError> {
        let expires_round = match req.max_duration_rounds {
            Some(dur) => Some(
                self.clock
                    .round
                    .checked_add(u64::from(dur))
                    .ok_or_else(|| LedgerError::Overflow("clock expiry overflow".to_string()))?,
            ),
            None => None,
        };
        let evicted = match &req.concurrency {
            Some(slot) => self.resolve_concurrency(&req.actor, slot, &req.evict_ids)?,
            None => Vec::new(),
        };
        let key = ClockInstanceKey::new(req.actor, req.clock_id);
        self.sustained_clocks.insert(
            key,
            SustainedClockState {
                mechanism_id: req.mechanism_id,
                display_name: req.display_name,
                concurrency: req.concurrency,
                started_round: self.clock.round,
                expires_round,
                linger_rounds: req.linger_rounds,
                lingering_until_round: None,
                active: true,
                on_cease_conditions: req.on_cease_conditions,
            },
        );
        Ok(evicted)
    }

    /// Cease an active sustained clock normally, triggering linger rounds and cease conditions.
    pub fn cease_clock(
        &mut self,
        actor: &ActorId,
        clock_id: &str,
    ) -> Result<Vec<ConditionId>, LedgerError> {
        let key = ClockInstanceKey::new(actor.clone(), clock_id.to_string());
        let Some(state) = self.sustained_clocks.get_mut(&key) else {
            return Ok(Vec::new());
        };
        if !state.active {
            return Ok(Vec::new());
        }
        let linger_until = if state.linger_rounds > 0 {
            Some(
                self.clock
                    .round
                    .checked_add(u64::from(state.linger_rounds))
                    .ok_or_else(|| LedgerError::Overflow("linger round overflow".to_string()))?,
            )
        } else {
            None
        };
        state.active = false;
        if let Some(until) = linger_until {
            state.lingering_until_round = Some(until);
        }
        let cease_conditions = state.on_cease_conditions.clone();
        let source_name = state.display_name.clone();
        for cond in &cease_conditions {
            self.apply_condition(
                actor.clone(),
                format!("cease:{clock_id}:{cond}"),
                cond.clone(),
                source_name.clone(),
                None,
            )?;
        }
        Ok(cease_conditions)
    }

    fn collect_marks_to_evict(
        &self,
        req: &ApplyMarkRequest,
        target_key: &RelationalMarkKey,
    ) -> Result<Vec<RelationalMarkKey>, LedgerError> {
        if req.max_targets_per_source == 0 {
            return Ok(Vec::new());
        }
        let now_round = self.clock.round;
        let mut active_for_source: Vec<(u64, u64, RelationalMarkKey)> = self
            .relational_marks
            .iter()
            .filter(|(k, m)| {
                *k != target_key
                    && k.source == req.source
                    && k.kind == req.kind
                    && m.active
                    && m.expires_round.is_none_or(|exp| exp > now_round)
            })
            .map(|(k, m)| (m.applied_round, m.applied_order, k.clone()))
            .collect();
        let cap = req.max_targets_per_source as usize;
        if active_for_source.len() < cap {
            return Ok(Vec::new());
        }
        if !req.replace_oldest_on_exceed {
            return Err(LedgerError::MarkTargetCapExceeded {
                source: req.source.clone(),
                kind: req.kind.clone(),
                max_targets: req.max_targets_per_source,
            });
        }
        active_for_source.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let remove_count = active_for_source
            .len()
            .saturating_add(1)
            .saturating_sub(cap);
        Ok(active_for_source
            .into_iter()
            .take(remove_count)
            .map(|(_, _, k)| k)
            .collect())
    }

    /// Apply a directed mark keyed strictly by `(Source, Kind, Target)` in Table 4.
    ///
    /// Enforces per-source `(source, kind)` target caps (`max_targets_per_source` /
    /// `replace_oldest_on_exceed`) without ever colliding with distinct sources marking
    /// the same target.
    pub fn apply_relational_mark(&mut self, req: ApplyMarkRequest) -> Result<(), LedgerError> {
        let lockout_key =
            LockoutKey::per_target(req.source.clone(), req.kind.clone(), req.target.clone());
        if let Some(lockout) = self.active_lockout(&lockout_key) {
            return Err(LedgerError::LockedOut {
                kind: req.kind,
                expires_seconds: lockout.expires_seconds,
            });
        }
        let expires_round = match req.duration_rounds {
            Some(dur) => Some(
                self.clock
                    .round
                    .checked_add(u64::from(dur))
                    .ok_or_else(|| LedgerError::Overflow("mark expiry overflow".to_string()))?,
            ),
            None => None,
        };
        let lockout_expires = match req.target_cooldown_hours {
            Some(hours) => {
                let duration_secs =
                    u64::from(hours)
                        .checked_mul(SECONDS_PER_HOUR)
                        .ok_or_else(|| {
                            LedgerError::Overflow("lockout duration overflow".to_string())
                        })?;
                let expires_seconds = self
                    .clock
                    .elapsed_seconds
                    .checked_add(duration_secs)
                    .ok_or_else(|| LedgerError::Overflow("lockout expiry overflow".to_string()))?;
                Some((hours, expires_seconds))
            }
            None => None,
        };
        let key = RelationalMarkKey::new(req.source.clone(), req.kind.clone(), req.target.clone());
        let to_evict = self.collect_marks_to_evict(&req, &key)?;
        let next_order = self
            .relational_marks
            .values()
            .map(|m| m.applied_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);

        for old_key in to_evict {
            self.relational_marks.remove(&old_key);
        }
        self.relational_marks.insert(
            key,
            RelationalMarkState {
                mechanism_id: req.mechanism_id,
                applied_round: self.clock.round,
                applied_order: next_order,
                expires_round,
                bypass_dr: req.bypass_dr,
                channel_deltas: req.channel_deltas,
                active: true,
            },
        );
        if let Some((hours, expires_seconds)) = lockout_expires {
            self.cooldown_lockouts.insert(
                lockout_key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds,
                    reason: format!("{} cooldown ({hours}h)", req.kind),
                },
            );
        }
        Ok(())
    }

    /// Extend an existing relational mark's remaining rounds (e.g. Witch *Cackle* +1 round).
    pub fn extend_relational_mark(
        &mut self,
        key: &RelationalMarkKey,
        extra_rounds: u32,
    ) -> Result<Option<u64>, LedgerError> {
        let Some(mark) = self.relational_marks.get_mut(key) else {
            return Err(LedgerError::MarkNotFound {
                source: key.source.clone(),
                kind: key.kind.clone(),
                target: key.target.clone(),
            });
        };
        if !mark.active {
            return Err(LedgerError::MarkNotFound {
                source: key.source.clone(),
                kind: key.kind.clone(),
                target: key.target.clone(),
            });
        }
        if let Some(current_exp) = mark.expires_round {
            let next_exp = current_exp
                .checked_add(u64::from(extra_rounds))
                .ok_or_else(|| LedgerError::Overflow("mark extension overflow".to_string()))?;
            mark.expires_round = Some(next_exp);
        }
        Ok(mark.expires_round)
    }
}
