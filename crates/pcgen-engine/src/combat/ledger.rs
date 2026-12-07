//! Canonical `EncounterLedger` adapters for `combat`:
//! - Active encounter conditions, confusion effects, stench auras, concealment wards,
//!   and temporary HP pools (Table 3 `sustained_clocks` + Table 8 `conditions` +
//!   non-destructive `suppression_masks` + Table 7 `cooldown_lockouts`).
//!
//! Keeps 100% backward-compatible `ClassPlay` mirror adapters while making
//! `EncounterLedger` authoritative in every `*_with_ledger` transition.

use super::conditions::apply_condition_suppression;
pub use super::conditions::ConditionSuppressionPreset;
use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::sync_ledger_hp_from_play,
        timed::{
            is_lockout_active, is_sustained_clock_active, record_lockout_seconds,
            sync_ledger_clock_from_seconds, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, EncounterCondition},
    combat::SpellCondition,
    encounter_ledger::{EncounterLedger, LockoutKey, StartClockRequest, TempHpEntry},
    mechanisms::{ActorId, ConditionId, MechanismId},
};

/// Table 3 sustained-clock prefix for timed encounter conditions.
pub const COMBAT_CONDITION_CLOCK_PREFIX: &str = "combat:cond_clock:";
/// Table 8 condition instance prefix for synced encounter conditions.
pub const COMBAT_CONDITION_INSTANCE_PREFIX: &str = "combat:cond:";
/// Table 3 sustained-clock prefix for active Confusion effects.
pub const COMBAT_CONFUSION_CLOCK_PREFIX: &str = "combat:confusion:";
/// Table 3 sustained-clock prefix for non-confusion timed spell combat effects.
pub const COMBAT_SPELL_EFFECT_CLOCK_PREFIX: &str = "combat:spell_effect:";
/// Table 8 condition instance prefix for synced active combat spell conditions.
pub const COMBAT_SPELL_CONDITION_PREFIX: &str = "combat:spell_cond:";
/// Table 3 sustained-clock prefix for active Ghoul Touch stench auras.
pub const COMBAT_STENCH_AURA_CLOCK_PREFIX: &str = "combat:stench_aura:";
/// Table 7 lockout kind for resolved Ghoul Touch stench exposures (per exposure ID).
pub const COMBAT_STENCH_RESOLVED_LOCKOUT_KIND: &str = "combat:stench_resolved";
/// Table 3 sustained-clock prefix for active concealment / nonvisual attack wards.
pub const COMBAT_CONCEALMENT_WARD_CLOCK_PREFIX: &str = "combat:concealment_ward:";
/// Table 3 sustained-clock prefix for timed temporary HP pools.
pub const COMBAT_TEMP_HP_CLOCK_PREFIX: &str = "combat:temp_hp:";

/// Paired `ClassPlay` + `EncounterLedger` result for combat ledger transitions.
#[derive(Debug)]
pub struct CombatLedgerOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
}

/// Request to apply a tracked combat condition to both `EncounterLedger` (Table 8 + Table 3)
/// and `ClassPlay`.
#[derive(Debug, Clone)]
pub struct CombatConditionRequest<'a> {
    pub target: &'a str,
    pub instance_key: &'a str,
    pub condition_name: &'a str,
    pub source: &'a str,
    pub duration_rounds: Option<u32>,
}

fn normalize_slug(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ':' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn seconds_to_rounds_ceil(seconds: u64) -> u32 {
    u32::try_from(seconds.div_ceil(SECONDS_PER_ROUND))
        .unwrap_or(u32::MAX)
        .max(1)
}

fn spell_condition_name(condition: &SpellCondition) -> Option<&'static str> {
    match condition {
        SpellCondition::Nauseated => Some("nauseated"),
        SpellCondition::Confused => Some("confused"),
        SpellCondition::Blinded => Some("blinded"),
        SpellCondition::Shaken => Some("shaken"),
        SpellCondition::Fatigued => Some("fatigued"),
        SpellCondition::Paralyzed => Some("paralyzed"),
        SpellCondition::Panicked => Some("panicked"),
        SpellCondition::Sickened => Some("sickened"),
        SpellCondition::AugmentFamiliar
        | SpellCondition::PhantomThreat
        | SpellCondition::Shield
        | SpellCondition::RayStrengthPenalty { .. }
        | SpellCondition::HellrimeDexterity
        | SpellCondition::AbilityPenalty { .. } => None,
    }
}

fn clear_prefixed_clocks(ledger: &mut EncounterLedger, prefix: &str) -> EngineResult<()> {
    let keys: Vec<(ActorId, String)> = ledger
        .sustained_clocks
        .keys()
        .filter(|key| key.clock_id.starts_with(prefix))
        .map(|key| (key.actor.clone(), key.clock_id.clone()))
        .collect();
    for (actor, clock_id) in keys {
        ledger
            .cease_clock(&actor, &clock_id)
            .map_err(ledger_error_to_engine_error)?;
    }
    Ok(())
}

fn clear_prefixed_conditions(ledger: &mut EncounterLedger, prefix: &str) {
    for state in ledger.conditions.values_mut() {
        state
            .active_conditions
            .retain(|entry| !entry.instance_id.starts_with(prefix));
    }
}

fn start_combat_clock(
    ledger: &mut EncounterLedger,
    actor: ActorId,
    clock_id: String,
    mechanism_id: &str,
    display_name: String,
    duration_rounds: Option<u32>,
) -> EngineResult<()> {
    ledger
        .start_clock(StartClockRequest {
            actor,
            clock_id,
            mechanism_id: MechanismId::new(mechanism_id),
            display_name,
            concurrency: None,
            max_duration_rounds: duration_rounds,
            linger_rounds: 0,
            on_cease_conditions: Vec::new(),
            evict_ids: Vec::new(),
        })
        .map(|_| ())
        .map_err(ledger_error_to_engine_error)
}

fn sync_encounter_conditions_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    clear_prefixed_clocks(ledger, COMBAT_CONDITION_CLOCK_PREFIX)?;
    clear_prefixed_conditions(ledger, COMBAT_CONDITION_INSTANCE_PREFIX);
    for (idx, entry) in state.scene.encounter.conditions.iter().enumerate() {
        let rounds = entry
            .remaining_seconds
            .map(|secs| seconds_to_rounds_ceil(u64::from(secs)));
        let slug = format!(
            "{}:{}:{idx}",
            normalize_slug(&entry.target),
            normalize_slug(&entry.name)
        );
        let actor = ActorId::new(entry.target.clone());
        let instance_id = format!("{COMBAT_CONDITION_INSTANCE_PREFIX}{slug}");
        ledger
            .apply_condition(
                actor.clone(),
                instance_id,
                ConditionId::new(entry.name.trim().to_ascii_lowercase()),
                entry.source.clone(),
                rounds,
            )
            .map_err(ledger_error_to_engine_error)?;
        if let Some(dur) = rounds {
            start_combat_clock(
                ledger,
                actor,
                format!("{COMBAT_CONDITION_CLOCK_PREFIX}{slug}"),
                "combat_condition",
                format!("{} ({})", entry.name, entry.source),
                Some(dur),
            )?;
        }
    }
    Ok(())
}

fn sync_spell_effects_and_stench_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    clear_prefixed_clocks(ledger, COMBAT_CONFUSION_CLOCK_PREFIX)?;
    clear_prefixed_clocks(ledger, COMBAT_SPELL_EFFECT_CLOCK_PREFIX)?;
    clear_prefixed_clocks(ledger, COMBAT_STENCH_AURA_CLOCK_PREFIX)?;
    clear_prefixed_conditions(ledger, COMBAT_SPELL_CONDITION_PREFIX);

    for (key, effect) in &state.combat.combat_state.effects {
        if effect.expires <= now {
            continue;
        }
        let rem_rounds = seconds_to_rounds_ceil(effect.expires - now);
        let slug = normalize_slug(key);
        let actor = ActorId::new(effect.target.clone());
        if let Some(cond_name) = spell_condition_name(&effect.condition) {
            ledger
                .apply_condition(
                    actor.clone(),
                    format!("{COMBAT_SPELL_CONDITION_PREFIX}{slug}"),
                    ConditionId::new(cond_name),
                    effect.name.clone(),
                    Some(rem_rounds),
                )
                .map_err(ledger_error_to_engine_error)?;
        }
        let prefix = if matches!(effect.condition, SpellCondition::Confused) {
            COMBAT_CONFUSION_CLOCK_PREFIX
        } else {
            COMBAT_SPELL_EFFECT_CLOCK_PREFIX
        };
        start_combat_clock(
            ledger,
            actor,
            format!("{prefix}{slug}"),
            "combat_spell_effect",
            effect.name.clone(),
            Some(rem_rounds),
        )?;
    }

    for (key, aura) in &state.combat.combat_state.stench {
        if aura.expires <= now {
            continue;
        }
        let rem_rounds = seconds_to_rounds_ceil(aura.expires - now);
        start_combat_clock(
            ledger,
            ActorId::new(aura.target.clone()),
            format!("{COMBAT_STENCH_AURA_CLOCK_PREFIX}{}", normalize_slug(key)),
            "combat_stench_aura",
            format!("Ghoul Touch Stench ({})", aura.casting),
            Some(rem_rounds),
        )?;
    }
    Ok(())
}

fn sync_concealment_wards_and_temp_hp_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    clear_prefixed_clocks(ledger, COMBAT_CONCEALMENT_WARD_CLOCK_PREFIX)?;
    clear_prefixed_clocks(ledger, COMBAT_TEMP_HP_CLOCK_PREFIX)?;

    for ward in &state.combat.external_attack_wards {
        if ward.ended.is_some() || ward.expires <= now {
            continue;
        }
        let rem_rounds = seconds_to_rounds_ceil(ward.expires - now);
        start_combat_clock(
            ledger,
            ActorId::new(ward.target.clone()),
            format!(
                "{COMBAT_CONCEALMENT_WARD_CLOCK_PREFIX}{}",
                normalize_slug(&ward.id)
            ),
            "combat_concealment_ward",
            format!("Concealment Ward ({:?})", ward.kind),
            Some(rem_rounds),
        )?;
    }

    for (target, pools) in &state.combat.combat_state.temporary {
        let actor = ActorId::new(target.clone());
        sync_ledger_hp_from_play(ledger, state, target);
        for (source, pool) in pools {
            if pool.remaining <= 0 || pool.expires <= now {
                continue;
            }
            let rem_rounds = seconds_to_rounds_ceil(pool.expires - now);
            let expires_round = ledger.clock.round.checked_add(u64::from(rem_rounds));
            ledger
                .conditions
                .entry(actor.clone())
                .or_default()
                .temp_hp_pools
                .insert(
                    source.clone(),
                    TempHpEntry {
                        remaining: pool.remaining,
                        expires_round,
                    },
                );
            start_combat_clock(
                ledger,
                actor.clone(),
                format!(
                    "{COMBAT_TEMP_HP_CLOCK_PREFIX}{}:{}",
                    normalize_slug(target),
                    normalize_slug(source)
                ),
                "combat_temp_hp",
                format!("Temp HP ({source})"),
                Some(rem_rounds),
            )?;
        }
    }
    Ok(())
}

/// Synchronize active combat conditions, confusion effects, stench auras, concealment wards,
/// and temporary HP pools from `state` into `ledger` while preserving non-destructive
/// suppression masks and Table 7 lockouts.
pub fn sync_combat_state_to_ledger(
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    sync_ledger_clock_from_seconds(ledger, state.scene.encounter.seconds)?;
    for target in state.scene.health.keys() {
        sync_ledger_hp_from_play(ledger, state, target);
    }
    sync_encounter_conditions_to_ledger(state, ledger)?;
    sync_spell_effects_and_stench_to_ledger(state, ledger)?;
    sync_concealment_wards_and_temp_hp_to_ledger(state, ledger)?;
    Ok(())
}

/// Returns `true` when `actor` has an active Confusion clock in Table 3 AND `confused` is not
/// suppressed by a Table 8 suppression mask (such as *Unbreakable Heart*).
pub fn is_confusion_active_in_ledger(ledger: &EncounterLedger, actor: &ActorId) -> bool {
    let cond = ConditionId::new("confused");
    if ledger.is_condition_suppressed(actor, &cond) {
        return false;
    }
    ledger.has_effective_condition(actor, &cond)
        || ledger.sustained_clocks.keys().any(|key| {
            &key.actor == actor
                && key.clock_id.starts_with(COMBAT_CONFUSION_CLOCK_PREFIX)
                && is_sustained_clock_active(ledger, actor, &key.clock_id)
        })
}

/// Returns `true` when stench aura `aura_key` on `origin` is active in Table 3.
pub fn is_stench_aura_active_in_ledger(
    ledger: &EncounterLedger,
    origin: &ActorId,
    aura_key: &str,
) -> bool {
    let clock_id = format!(
        "{COMBAT_STENCH_AURA_CLOCK_PREFIX}{}",
        normalize_slug(aura_key)
    );
    is_sustained_clock_active(ledger, origin, &clock_id)
}

/// Returns `true` when concealment ward `ward_id` on `target` is active in Table 3.
pub fn is_concealment_ward_active_in_ledger(
    ledger: &EncounterLedger,
    target: &ActorId,
    ward_id: &str,
) -> bool {
    let clock_id = format!(
        "{COMBAT_CONCEALMENT_WARD_CLOCK_PREFIX}{}",
        normalize_slug(ward_id)
    );
    is_sustained_clock_active(ledger, target, &clock_id)
}

/// Lists active combat condition/confusion/stench/concealment clock IDs for `actor`.
pub fn active_combat_condition_clocks(ledger: &EncounterLedger, actor: &ActorId) -> Vec<String> {
    ledger
        .sustained_clocks
        .keys()
        .filter(|key| {
            &key.actor == actor
                && (key.clock_id.starts_with(COMBAT_CONDITION_CLOCK_PREFIX)
                    || key.clock_id.starts_with(COMBAT_CONFUSION_CLOCK_PREFIX)
                    || key.clock_id.starts_with(COMBAT_SPELL_EFFECT_CLOCK_PREFIX)
                    || key.clock_id.starts_with(COMBAT_STENCH_AURA_CLOCK_PREFIX)
                    || key
                        .clock_id
                        .starts_with(COMBAT_CONCEALMENT_WARD_CLOCK_PREFIX))
                && is_sustained_clock_active(ledger, actor, &key.clock_id)
        })
        .map(|key| key.clock_id.clone())
        .collect()
}

fn require_not_incapacitated_in_ledger(
    ledger: &EncounterLedger,
    target: &ActorId,
) -> EngineResult<()> {
    for blocking in [
        "paralyzed",
        "bound",
        "immobilized",
        "dazed",
        "fascinated",
        "stunned",
        "unconscious",
    ] {
        if ledger.has_effective_condition(target, &ConditionId::new(blocking)) {
            return Err(EngineError::rule_failure(format!(
                "Cannot stand up while effectively {blocking} in EncounterLedger"
            )));
        }
    }
    Ok(())
}

impl Engine {
    /// Build a fresh [`EncounterLedger`] synchronized from `d.class_play` combat state.
    pub fn sync_combat_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_combat_state_to_ledger(&d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    /// Apply a tracked combat condition to Table 8 (`conditions`) and Table 3 (`sustained_clocks`)
    /// in `EncounterLedger`, mirroring it onto `ClassPlay`.
    pub fn apply_combat_condition_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: CombatConditionRequest<'_>,
    ) -> EngineResult<CombatLedgerOutcome> {
        if req.target.trim().is_empty()
            || req.instance_key.trim().is_empty()
            || req.condition_name.trim().is_empty()
            || req.source.trim().is_empty()
        {
            return Err(EngineError::invalid_input(
                "Combat condition requires non-empty target, instance key, condition name, and source",
            ));
        }
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let actor = ActorId::new(req.target);
        let cond_slug = normalize_slug(req.condition_name);
        let key_slug = normalize_slug(req.instance_key);
        let instance_id = format!("{COMBAT_CONDITION_INSTANCE_PREFIX}{key_slug}");
        next_ledger
            .apply_condition(
                actor.clone(),
                instance_id,
                ConditionId::new(cond_slug.clone()),
                req.source.to_string(),
                req.duration_rounds,
            )
            .map_err(ledger_error_to_engine_error)?;
        if let Some(dur) = req.duration_rounds {
            start_combat_clock(
                &mut next_ledger,
                actor,
                format!("{COMBAT_CONDITION_CLOCK_PREFIX}{key_slug}"),
                "combat_condition",
                format!("{} ({})", req.condition_name, req.source),
                Some(dur),
            )?;
        }
        let mut state = d.class_play.clone();
        state.scene.encounter.conditions.push(EncounterCondition {
            source: req.source.to_string(),
            target: req.target.to_string(),
            name: cond_slug,
            remaining_seconds: req.duration_rounds.map(|r| {
                u32::try_from(u64::from(r).saturating_mul(SECONDS_PER_ROUND)).unwrap_or(u32::MAX)
            }),
            aura_radius_feet: None,
        });
        let play = crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Applied combat condition {} to {} (source: {}) in EncounterLedger and ClassPlay",
                req.condition_name, req.target, req.source
            )],
        )?;
        Ok(CombatLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Apply a non-destructive condition suppression mask (*Unbreakable Heart*, *Remove Fear*,
    /// *Death Ward*) to `target` in `ledger`, keeping underlying Table 8 conditions and
    /// Table 3 clocks ticking intact.
    pub fn apply_condition_suppression_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        preset: ConditionSuppressionPreset,
        duration_rounds: Option<u32>,
    ) -> EngineResult<EncounterLedger> {
        if target.trim().is_empty() {
            return Err(EngineError::invalid_input(
                "Suppression mask target is required",
            ));
        }
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        apply_condition_suppression(
            &mut next_ledger,
            &ActorId::new("self"),
            &ActorId::new(target),
            preset,
            duration_rounds,
        )?;
        Ok(next_ledger)
    }

    /// Stand `target` up from prone with `EncounterLedger` Table 8 authority:
    /// rejects if `target` is incapacitated in Table 8 (even if `ClassPlay` conditions were
    /// cleared) or lacks `prone` in both `EncounterLedger` and `ClassPlay`.
    pub fn stand_actor_from_prone_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        move_available: bool,
        opportunities_resolved: bool,
    ) -> EngineResult<CombatLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let actor_id = ActorId::new(target);
        require_not_incapacitated_in_ledger(&next_ledger, &actor_id)?;

        let mut working = d.clone();
        let ledger_has_prone =
            next_ledger.has_effective_condition(&actor_id, &ConditionId::new("prone"));
        if ledger_has_prone && !super::conditions::condition(&working.class_play, target, "prone") {
            working
                .class_play
                .scene
                .encounter
                .conditions
                .push(EncounterCondition {
                    source: "EncounterLedger".into(),
                    target: target.into(),
                    name: "prone".into(),
                    remaining_seconds: None,
                    aura_radius_feet: None,
                });
        }
        let play =
            self.stand_actor_from_prone(&working, target, move_available, opportunities_resolved)?;
        next_ledger.remove_condition(&actor_id, &ConditionId::new("prone"));
        Ok(CombatLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Resolve a Ghoul Touch stench exposure with `EncounterLedger` Table 7 lockout and
    /// Table 8 `sickened` / Table 3 clock authority.
    pub fn resolve_stench_exposure_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        id: &str,
        roll: Option<u32>,
    ) -> EngineResult<CombatLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let lockout_key = LockoutKey::per_target(
            ActorId::new("self"),
            COMBAT_STENCH_RESOLVED_LOCKOUT_KIND,
            ActorId::new(id),
        );
        if is_lockout_active(&next_ledger, &lockout_key) {
            return Err(EngineError::rule_failure(
                "Stench exposure already resolved in EncounterLedger",
            ));
        }
        let play = self.resolve_stench_exposure_optional(d, id, roll)?;
        if let Some(exposure) = play.state.combat.combat_state.exposures.get(id) {
            if exposure.saved.is_some() && !exposure.class_poison_immune {
                let remaining = play
                    .state
                    .combat
                    .combat_state
                    .stench
                    .get(&exposure.aura)
                    .map(|aura| {
                        aura.expires
                            .saturating_sub(play.state.scene.encounter.seconds)
                    })
                    .unwrap_or(SECONDS_PER_ROUND)
                    .max(SECONDS_PER_ROUND);
                record_lockout_seconds(
                    &mut next_ledger,
                    lockout_key,
                    remaining,
                    format!("Resolved stench exposure {id}"),
                )?;
            }
        }
        sync_combat_state_to_ledger(&play.state, &mut next_ledger)?;
        Ok(CombatLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }

    /// Queue melee blindness/concealment percentiles and synchronize active concealment wards
    /// into `EncounterLedger` Table 3.
    pub fn queue_blind_melee_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        die: u32,
        retry: Option<u32>,
    ) -> EngineResult<CombatLedgerOutcome> {
        let mut next_ledger = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next_ledger, d.class_play.scene.encounter.seconds)?;
        let play = self.queue_blind_melee(d, target, die, retry)?;
        sync_combat_state_to_ledger(&play.state, &mut next_ledger)?;
        Ok(CombatLedgerOutcome {
            play,
            ledger: next_ledger,
        })
    }
}

#[cfg(test)]
mod combat_ledger_tests {
    use super::*;
    use pcgen_core::{
        class_play::{SceneActor, TargetBody, TargetPath},
        combat::{ActiveSpell, AttackWardKind, ExternalAttackWard, StenchAura, StenchExposure},
        CompiledRulePack,
    };

    fn test_actor() -> SceneActor {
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
        }
    }

    #[test]
    fn sync_and_suppression_preserve_confusion_stench_and_concealment_clocks() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut draft = CharacterDraft::default();
        draft.class_play.scene.encounter.seconds = 12;
        draft
            .class_play
            .scene
            .actors
            .insert("self".into(), test_actor());
        draft.class_play.combat.combat_state.effects.insert(
            "conf_1".into(),
            ActiveSpell {
                casting: "cast_conf".into(),
                name: "Confusion".into(),
                target: "self".into(),
                caster_level: 7,
                expires: 54,
                condition: SpellCondition::Confused,
            },
        );
        draft.class_play.combat.combat_state.stench.insert(
            "ghoul_1".into(),
            StenchAura {
                casting: "cast_ghoul".into(),
                target: "ghoul".into(),
                caster_level: 5,
                dc: 15,
                expires: 42,
                radius_feet: 10,
            },
        );
        draft
            .class_play
            .combat
            .external_attack_wards
            .push(ExternalAttackWard {
                id: "entropic_1".into(),
                target: "self".into(),
                kind: AttackWardKind::EntropicShield,
                started: 0,
                expires: 72,
                ended: None,
                source: "Entropic Shield".into(),
            });

        let ledger = match engine.sync_combat_encounter_ledger(&draft) {
            Ok(l) => l,
            Err(err) => panic!("combat sync failed: {err}"),
        };
        let self_id = ActorId::new("self");
        assert!(is_confusion_active_in_ledger(&ledger, &self_id));
        assert!(is_stench_aura_active_in_ledger(
            &ledger,
            &ActorId::new("ghoul"),
            "ghoul_1"
        ));
        assert!(is_concealment_ward_active_in_ledger(
            &ledger,
            &self_id,
            "entropic_1"
        ));
        assert!(active_combat_condition_clocks(&ledger, &self_id).len() >= 2);

        // Unbreakable Heart suppresses Confusion for 2 rounds without erasing its clock.
        let mut suppressed = match engine.apply_condition_suppression_with_ledger(
            &draft,
            &ledger,
            "self",
            ConditionSuppressionPreset::UnbreakableHeart,
            Some(2),
        ) {
            Ok(l) => l,
            Err(err) => panic!("suppression failed: {err}"),
        };
        assert!(!is_confusion_active_in_ledger(&suppressed, &self_id));
        assert!(suppressed.advance_rounds(2).is_ok());
        assert!(is_confusion_active_in_ledger(&suppressed, &self_id));
    }

    #[test]
    fn ledger_enforces_incapacitation_on_stand_up_and_stench_lockout() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut draft = CharacterDraft::default();
        draft
            .class_play
            .scene
            .actors
            .insert("self".into(), test_actor());
        draft
            .class_play
            .scene
            .encounter
            .conditions
            .push(EncounterCondition {
                source: "Trip".into(),
                target: "self".into(),
                name: "prone".into(),
                remaining_seconds: None,
                aura_radius_feet: None,
            });
        let mut ledger = match engine.sync_combat_encounter_ledger(&draft) {
            Ok(l) => l,
            Err(err) => panic!("sync failed: {err}"),
        };
        assert!(ledger
            .apply_condition(
                ActorId::new("self"),
                "stun_override".into(),
                ConditionId::new("stunned"),
                "Stunning Fist".into(),
                Some(2),
            )
            .is_ok());
        // Even though ClassPlay has no stunned condition, EncounterLedger rejects standing up.
        assert!(matches!(
            engine.stand_actor_from_prone_with_ledger(&draft, &ledger, "self", true, true),
            Err(EngineError::RuleFailure(_))
        ));

        // Clearing stunned lets stand-up succeed and removes prone from both ledger & ClassPlay.
        ledger.remove_condition(&ActorId::new("self"), &ConditionId::new("stunned"));
        let stood =
            match engine.stand_actor_from_prone_with_ledger(&draft, &ledger, "self", true, true) {
                Ok(out) => out,
                Err(err) => panic!("stand up failed: {err}"),
            };
        assert!(!stood
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("prone")));

        // Table 7 stench lockout rejects duplicate resolution even if ClassPlay exposure is reopened.
        let mut stench_ledger = stood.ledger;
        let lock_key = LockoutKey::per_target(
            ActorId::new("self"),
            COMBAT_STENCH_RESOLVED_LOCKOUT_KIND,
            ActorId::new("ghoul_1:self"),
        );
        assert!(
            record_lockout_seconds(&mut stench_ledger, lock_key, 60, "already resolved").is_ok()
        );
        draft.class_play.combat.combat_state.exposures.insert(
            "ghoul_1:self".into(),
            StenchExposure {
                aura: "ghoul_1".into(),
                target: "self".into(),
                saved: None,
                class_poison_immune: false,
            },
        );
        assert!(matches!(
            engine.resolve_stench_exposure_with_ledger(
                &draft,
                &stench_ledger,
                "ghoul_1:self",
                Some(15)
            ),
            Err(EngineError::RuleFailure(_))
        ));
    }
}
