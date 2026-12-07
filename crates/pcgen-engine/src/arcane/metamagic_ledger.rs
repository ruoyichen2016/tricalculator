//! Canonical `EncounterLedger` Table 2 daily pool adapters for metamagic resources
//! (Incantatrix Cooperative Metamagic / Metamagic Effect, Sudden Metamagic feats,
//! Instant Metamagic, and Metamagic Rods).

use crate::{
    class_play::PlayResult,
    metamagic::MetamagicResolution,
    primitives::{
        pool::{
            ledger_pool_counter, spend_ledger_pool, sync_ledger_pool, DailyCounter,
            LedgerPoolSpendRequest,
        },
        timed::sync_ledger_clock_from_seconds,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::EncounterLedger,
    magic::{MetamagicMode, MetamagicRequest, SpellRule},
    mechanisms::{ActorId, PoolId, PoolResetCadence},
};

/// Prefix for Incantatrix / class metamagic feature daily pools in `EncounterLedger.pools`.
pub const METAMAGIC_FEATURE_POOL_PREFIX: &str = "metamagic:feature:";
/// Prefix for Sudden Metamagic daily pools (`1/day`) in `EncounterLedger.pools`.
pub const SUDDEN_METAMAGIC_POOL_PREFIX: &str = "metamagic:sudden:";
/// Pool ID for Instant Metamagic daily uses in `EncounterLedger.pools`.
pub const INSTANT_METAMAGIC_POOL_ID: &str = "metamagic:instant";
/// Prefix for Metamagic Rod daily charge pools (`3/day`) in `EncounterLedger.pools`.
pub const METAMAGIC_ROD_POOL_PREFIX: &str = "metamagic:rod:";
/// Standard D&D 3.5e daily charge capacity for a metamagic rod.
pub const DEFAULT_METAMAGIC_ROD_USES_PER_DAY: u32 = 3;

const SUDDEN_RULES: &[SpellRule] = &[
    SpellRule::Empower,
    SpellRule::Enlarge,
    SpellRule::Extend,
    SpellRule::Maximize,
    SpellRule::Quicken,
    SpellRule::Silent,
    SpellRule::Still,
    SpellRule::Widen,
];

/// Canonical `ClassPlay.scene.resources.daily` key for a [`MetamagicMode`].
pub const fn metamagic_mode_daily_key(mode: MetamagicMode) -> &'static str {
    match mode {
        MetamagicMode::Cooperative => "Cooperative Metamagic",
        MetamagicMode::Effect => "Metamagic Effect",
    }
}

/// Canonical Table 2 [`PoolId`] for a class [`MetamagicMode`] daily pool.
pub fn metamagic_mode_pool_id(mode: MetamagicMode) -> PoolId {
    let slug = match mode {
        MetamagicMode::Cooperative => "cooperative",
        MetamagicMode::Effect => "effect",
    };
    PoolId::new(format!("{METAMAGIC_FEATURE_POOL_PREFIX}{slug}"))
}

/// Canonical Table 2 [`PoolId`] for a Sudden Metamagic feat daily pool.
pub fn sudden_metamagic_pool_id(rule: SpellRule) -> PoolId {
    PoolId::new(format!(
        "{SUDDEN_METAMAGIC_POOL_PREFIX}{}",
        crate::magic::serde_rule_name(rule)
    ))
}

/// Canonical Table 2 [`PoolId`] for a Metamagic Rod daily charge pool.
pub fn metamagic_rod_pool_id(rod_id: &str) -> EngineResult<PoolId> {
    let trimmed = rod_id.trim();
    if trimmed.is_empty() {
        return Err(EngineError::invalid_input(
            "Identify the metamagic rod before tracking its daily charges",
        ));
    }
    Ok(PoolId::new(format!(
        "{METAMAGIC_ROD_POOL_PREFIX}{}",
        trimmed.to_ascii_lowercase()
    )))
}

/// Register or synchronize a metamagic rod daily charge pool in Table 2 (`pools`).
pub fn register_metamagic_rod_pool(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    rod_id: &str,
    uses_per_day: u32,
) -> EngineResult<PoolId> {
    if uses_per_day == 0 {
        return Err(EngineError::invalid_input(
            "Metamagic rod daily capacity must be positive",
        ));
    }
    let pool_id = metamagic_rod_pool_id(rod_id)?;
    let existing = ledger_pool_counter(ledger, actor, &pool_id, uses_per_day);
    sync_ledger_pool(
        ledger,
        actor,
        &pool_id,
        DailyCounter {
            spent: existing.spent.min(uses_per_day),
            capacity: uses_per_day,
        },
        PoolResetCadence::Daily,
    );
    Ok(pool_id)
}

/// Spend one daily use from a Sudden Metamagic pool in Table 2 (`pools`), keeping
/// `state.scene.resources.sudden_spent` synchronized when provided.
pub fn spend_sudden_metamagic_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    rule: SpellRule,
    uses_per_day: u32,
) -> EngineResult<DailyCounter> {
    if uses_per_day == 0 {
        return Err(EngineError::rule_failure(
            "This Sudden metamagic daily use is unavailable",
        ));
    }
    let pool_id = sudden_metamagic_pool_id(rule);
    let (_, counter) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity: uses_per_day,
            amount: 1,
            cadence: PoolResetCadence::Daily,
            clamp_to_remaining: false,
        },
    )?;
    if let Some(play) = state {
        let key = crate::magic::serde_rule_name(rule).to_string();
        play.scene.resources.sudden_spent.insert(key, counter.spent);
    }
    Ok(counter)
}

/// Spend one daily charge from a Metamagic Rod pool in Table 2 (`pools`), keeping
/// `state.scene.resources.daily` synchronized when provided.
pub fn spend_metamagic_rod_in_ledger(
    ledger: &mut EncounterLedger,
    state: Option<&mut ClassPlay>,
    actor: &ActorId,
    rod_id: &str,
    uses_per_day: u32,
) -> EngineResult<DailyCounter> {
    let pool_id = register_metamagic_rod_pool(ledger, actor, rod_id, uses_per_day)?;
    let (_, counter) = spend_ledger_pool(
        ledger,
        LedgerPoolSpendRequest {
            actor,
            pool_id: &pool_id,
            capacity: uses_per_day,
            amount: 1,
            cadence: PoolResetCadence::Daily,
            clamp_to_remaining: false,
        },
    )?;
    if let Some(play) = state {
        play.scene
            .resources
            .daily
            .insert(pool_id.as_str().to_string(), counter.spent);
    }
    Ok(counter)
}

/// Synchronize class metamagic feature daily pools, Sudden Metamagic pools, Instant Metamagic,
/// and Metamagic Rod daily pools from `draft` / `state` onto `EncounterLedger` Table 2.
pub fn sync_metamagic_pools_to_ledger(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    let self_actor = ActorId::new("self");
    let snapshot = engine.evaluate(draft);
    let levels = crate::engine::effective_class_levels(engine.pack(), draft);

    for level_entry in &levels {
        let Some(magic) = engine.class_magic(&level_entry.class_id) else {
            continue;
        };
        for feature in &magic.metamagic_features {
            if level_entry.level < feature.at_level {
                continue;
            }
            if let Some(&ability) = snapshot.stats.get(&feature.uses_ability) {
                let capacity =
                    (feature.uses_base as i32 + (ability - 10).div_euclid(2)).max(0) as u32;
                let daily_key = metamagic_mode_daily_key(feature.mode);
                let pool_id = metamagic_mode_pool_id(feature.mode);
                sync_ledger_pool(
                    ledger,
                    &self_actor,
                    &pool_id,
                    DailyCounter::from_map(&state.scene.resources.daily, daily_key, capacity),
                    PoolResetCadence::Daily,
                );
            }
        }
    }

    let instant_cap = crate::class_features::instant_uses(engine.pack(), draft);
    if instant_cap > 0 || state.scene.resources.instant_spent > 0 {
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(INSTANT_METAMAGIC_POOL_ID),
            DailyCounter {
                spent: state.scene.resources.instant_spent,
                capacity: instant_cap.max(state.scene.resources.instant_spent),
            },
            PoolResetCadence::Daily,
        );
    }

    for &rule in SUDDEN_RULES {
        let key = crate::magic::serde_rule_name(rule);
        let granted = crate::class_features::sudden_granted(engine.pack(), draft, rule);
        let spent = state
            .scene
            .resources
            .sudden_spent
            .get(key)
            .copied()
            .unwrap_or(0);
        if granted || spent > 0 {
            sync_ledger_pool(
                ledger,
                &self_actor,
                &sudden_metamagic_pool_id(rule),
                DailyCounter {
                    spent,
                    capacity: if granted { 1 } else { spent },
                },
                PoolResetCadence::Daily,
            );
        }
    }

    for (key, &spent) in &state.scene.resources.daily {
        if key.starts_with(METAMAGIC_ROD_POOL_PREFIX) {
            let pool_id = PoolId::new(key.as_str());
            let existing = ledger_pool_counter(
                ledger,
                &self_actor,
                &pool_id,
                DEFAULT_METAMAGIC_ROD_USES_PER_DAY,
            );
            let capacity = existing
                .capacity
                .max(DEFAULT_METAMAGIC_ROD_USES_PER_DAY)
                .max(spent);
            sync_ledger_pool(
                ledger,
                &self_actor,
                &pool_id,
                DailyCounter { spent, capacity },
                PoolResetCadence::Daily,
            );
        }
    }

    Ok(())
}

/// Paired metamagic preview + canonical `EncounterLedger` outcome.
#[derive(Debug)]
pub struct MetamagicLedgerOutcome {
    pub resolution: MetamagicResolution,
    pub ledger: EncounterLedger,
    pub pool_after: DailyCounter,
}

impl Engine {
    /// Project metamagic feature, Sudden Metamagic, Instant Metamagic, and Metamagic Rod
    /// daily pools from `draft` onto `draft.encounter_ledger`.
    pub fn sync_metamagic_encounter_ledger(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = draft.encounter_ledger.clone();
        sync_metamagic_pools_to_ledger(self, draft, &draft.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Resolve a class metamagic feature attempt (`Cooperative Metamagic` / `Metamagic Effect`)
    /// reading and debiting its canonical Table 2 daily pool in `EncounterLedger`.
    pub fn metamagic_preview_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        request: &MetamagicRequest,
    ) -> EngineResult<MetamagicLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, draft.class_play.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = metamagic_mode_pool_id(request.mode);
        let existing_spent = ledger_pool_counter(&next_ledger, &self_actor, &pool_id, 0).spent;

        let mut merged = request.clone();
        merged.spent = merged.spent.max(existing_spent);
        let resolution = self.metamagic_preview(draft, &merged)?;

        sync_ledger_pool(
            &mut next_ledger,
            &self_actor,
            &pool_id,
            DailyCounter {
                spent: merged.spent,
                capacity: resolution.uses_per_day,
            },
            PoolResetCadence::Daily,
        );
        let (_, pool_after) = spend_ledger_pool(
            &mut next_ledger,
            LedgerPoolSpendRequest {
                actor: &self_actor,
                pool_id: &pool_id,
                capacity: resolution.uses_per_day,
                amount: 1,
                cadence: PoolResetCadence::Daily,
                clamp_to_remaining: false,
            },
        )?;
        Ok(MetamagicLedgerOutcome {
            resolution,
            ledger: next_ledger,
            pool_after,
        })
    }

    /// Spend one daily charge from a Metamagic Rod across both `ClassPlay` and `EncounterLedger`.
    pub fn spend_metamagic_rod_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        rod_id: &str,
        uses_per_day: u32,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        let mut state = draft.class_play.clone();
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, state.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id =
            register_metamagic_rod_pool(&mut next_ledger, &self_actor, rod_id, uses_per_day)?;
        let daily_key = pool_id.as_str().to_string();
        let mirror_spent = state
            .scene
            .resources
            .daily
            .get(&daily_key)
            .copied()
            .unwrap_or(0);
        let ledger_spent =
            ledger_pool_counter(&next_ledger, &self_actor, &pool_id, uses_per_day).spent;
        let synced_spent = mirror_spent.max(ledger_spent);
        sync_ledger_pool(
            &mut next_ledger,
            &self_actor,
            &pool_id,
            DailyCounter {
                spent: synced_spent,
                capacity: uses_per_day,
            },
            PoolResetCadence::Daily,
        );
        let counter = spend_metamagic_rod_in_ledger(
            &mut next_ledger,
            Some(&mut state),
            &self_actor,
            rod_id,
            uses_per_day,
        )?;
        let play = crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Metamagic rod {rod_id}: daily charge {}/{} spent.",
                counter.spent, counter.capacity
            )],
        )?;
        Ok((play, next_ledger))
    }

    /// Spend one Sudden Metamagic daily use across both `ClassPlay` and `EncounterLedger`.
    pub fn spend_sudden_metamagic_with_ledger(
        &self,
        draft: &CharacterDraft,
        ledger: &EncounterLedger,
        rule: SpellRule,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        if !crate::class_features::sudden_granted(self.pack(), draft, rule) {
            return Err(EngineError::rule_failure(
                "Sudden metamagic is not granted by an acquired class level",
            ));
        }
        let mut state = draft.class_play.clone();
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, state.scene.encounter.seconds)?;
        let self_actor = ActorId::new("self");
        let pool_id = sudden_metamagic_pool_id(rule);
        let key = crate::magic::serde_rule_name(rule);
        let mirror_spent = state
            .scene
            .resources
            .sudden_spent
            .get(key)
            .copied()
            .unwrap_or(0);
        let ledger_spent = ledger_pool_counter(&next_ledger, &self_actor, &pool_id, 1).spent;
        sync_ledger_pool(
            &mut next_ledger,
            &self_actor,
            &pool_id,
            DailyCounter {
                spent: mirror_spent.max(ledger_spent),
                capacity: 1,
            },
            PoolResetCadence::Daily,
        );
        let counter = spend_sudden_metamagic_in_ledger(
            &mut next_ledger,
            Some(&mut state),
            &self_actor,
            rule,
            1,
        )?;
        let play = crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Sudden {key}: daily use {}/{} spent.",
                counter.spent, counter.capacity
            )],
        )?;
        Ok((play, next_ledger))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metamagic_rod_and_sudden_pools_enforce_daily_caps_and_reset() {
        let mut ledger = EncounterLedger::new();
        let mut play = ClassPlay::default();
        let actor = ActorId::new("self");

        for expected in 1..=3 {
            let counter = match spend_metamagic_rod_in_ledger(
                &mut ledger,
                Some(&mut play),
                &actor,
                "lesser_extend",
                DEFAULT_METAMAGIC_ROD_USES_PER_DAY,
            ) {
                Ok(c) => c,
                Err(err) => panic!("rod spend {expected} failed: {err}"),
            };
            assert_eq!(counter.spent, expected);
            assert_eq!(counter.remaining(), 3 - expected);
        }

        let exhausted = spend_metamagic_rod_in_ledger(
            &mut ledger,
            Some(&mut play),
            &actor,
            "lesser_extend",
            DEFAULT_METAMAGIC_ROD_USES_PER_DAY,
        );
        assert!(matches!(exhausted, Err(EngineError::RuleFailure(_))));

        let sudden_ok = spend_sudden_metamagic_in_ledger(
            &mut ledger,
            Some(&mut play),
            &actor,
            SpellRule::Empower,
            1,
        );
        assert!(sudden_ok.is_ok());
        assert_eq!(play.scene.resources.sudden_spent.get("empower"), Some(&1));

        let sudden_exhausted = spend_sudden_metamagic_in_ledger(
            &mut ledger,
            Some(&mut play),
            &actor,
            SpellRule::Empower,
            1,
        );
        assert!(matches!(sudden_exhausted, Err(EngineError::RuleFailure(_))));

        ledger.reset_cadence(PoolResetCadence::Daily);
        let rod_pool = match metamagic_rod_pool_id("lesser_extend") {
            Ok(id) => id,
            Err(err) => panic!("rod pool id failed: {err}"),
        };
        assert_eq!(
            ledger_pool_counter(&ledger, &actor, &rod_pool, 3).remaining(),
            3
        );
        assert_eq!(
            ledger_pool_counter(
                &ledger,
                &actor,
                &sudden_metamagic_pool_id(SpellRule::Empower),
                1
            )
            .remaining(),
            1
        );
    }
}
