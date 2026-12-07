use super::types::{
    AcquireLeaseRequest, ActiveAuraState, AuraConsentKey, CooldownLockout, DailyChoiceLockKey,
    EncounterLedger, LedgerError, LockoutKey, TimedOverlayLease,
};
use crate::coords::{AuraSourceKey, LeaseId};
use crate::mechanisms::{ActorId, AuraConsent};
use std::collections::BTreeMap;

impl EncounterLedger {
    /// Acquire an encounter-timed overlay lease keyed by a fresh monotonic [`LeaseId`].
    ///
    /// Enforces `daily_choice_lock` (e.g. *Paragon Surge*) and concurrency group displacement
    /// (supporting Brawler *Martial Flexibility* sequential chains and independent Swift leases).
    /// All fallible checks (daily lock compatibility, expiry overflow, lease ID overflow, and
    /// concurrency eviction) run before mutating `daily_choice_locks` or `timed_overlays`.
    pub fn acquire_timed_overlay(
        &mut self,
        req: AcquireLeaseRequest,
    ) -> Result<(LeaseId, Vec<String>), LedgerError> {
        let mut pending_daily_lock: Option<DailyChoiceLockKey> = None;
        if let Some(lock_key) = &req.daily_lock_key {
            let dkey = DailyChoiceLockKey::new(req.actor.clone(), lock_key.clone());
            if let Some(locked) = self.daily_choice_locks.get(&dkey) {
                if locked != &req.granted_choices {
                    return Err(LedgerError::DailyChoiceLocked {
                        lock_key: lock_key.clone(),
                        locked_choices: locked.clone(),
                    });
                }
            } else {
                pending_daily_lock = Some(dkey);
            }
        }

        let expires_round = self
            .clock
            .round
            .checked_add(u64::from(req.duration_rounds))
            .ok_or_else(|| LedgerError::Overflow("timed overlay expiry overflow".to_string()))?;
        if self.clock.next_lease_id.next().is_none() {
            return Err(LedgerError::Overflow(
                "LeaseId counter overflow".to_string(),
            ));
        }

        let evicted = match &req.concurrency {
            Some(slot) => self.resolve_concurrency(&req.actor, slot, &req.evict_ids)?,
            None => Vec::new(),
        };

        let lease_id = self.allocate_lease_id()?;
        if let Some(dkey) = pending_daily_lock {
            self.daily_choice_locks
                .insert(dkey, req.granted_choices.clone());
        }
        self.timed_overlays.insert(
            lease_id,
            TimedOverlayLease {
                lease_id,
                actor: req.actor,
                mechanism_id: req.mechanism_id,
                overlay_kind: req.overlay_kind,
                concurrency: req.concurrency,
                granted_choices: req.granted_choices,
                started_round: self.clock.round,
                expires_round,
                action_cost: req.action_cost,
                daily_lock_key: req.daily_lock_key,
            },
        );
        Ok((lease_id, evicted))
    }

    /// Register or update an active projected aura in Table 6.
    pub fn set_active_aura(&mut self, aura: ActiveAuraState) {
        self.active_auras.insert(aura.source_key.clone(), aura);
    }

    /// Record a recipient's consent stance toward an active aura (e.g. Skald *Inspired Rage*).
    pub fn set_aura_consent(
        &mut self,
        recipient: ActorId,
        source_key: AuraSourceKey,
        consent: AuraConsent,
    ) -> Result<(), LedgerError> {
        if consent == AuraConsent::UseOwnRageStats {
            if let Some(aura) = self.active_auras.get(&source_key) {
                if !aura.own_rage_override_allowed {
                    return Err(LedgerError::ConsentOverrideDisallowed { source_key });
                }
            }
        }
        self.aura_consents
            .insert(AuraConsentKey::new(recipient, source_key), consent);
        Ok(())
    }

    /// Effective consent stance for `(recipient, source_key)`.
    pub fn aura_consent(&self, recipient: &ActorId, source_key: &AuraSourceKey) -> AuraConsent {
        let key = AuraConsentKey::new(recipient.clone(), source_key.clone());
        self.aura_consents
            .get(&key)
            .copied()
            .unwrap_or(AuraConsent::Decline)
    }

    /// Return all explicit aura consent choices recorded for `recipient`, keyed by [`AuraSourceKey`].
    pub fn aura_consents_for(&self, recipient: &ActorId) -> BTreeMap<AuraSourceKey, AuraConsent> {
        self.aura_consents
            .iter()
            .filter(|(key, _)| &key.recipient == recipient)
            .map(|(key, &consent)| (key.source_key.clone(), consent))
            .collect()
    }

    /// Return the active lockout record for `key` if not yet expired at current `elapsed_seconds`.
    pub fn active_lockout(&self, key: &LockoutKey) -> Option<&CooldownLockout> {
        self.cooldown_lockouts
            .get(key)
            .filter(|entry| entry.expires_seconds > self.clock.elapsed_seconds)
    }
}
