//! Inspire Greatness: https://www.d20srd.org/srd/classes/bard.htm#inspireGreatness
use crate::bard::performance::{
    check_target_limit_checked, consume_daily_music_use, finish_checked,
    refresh_lingering_performances, require_actor, spend_music_start_checked,
    stop_hearing_in_group_checked, stop_performance_checked, validate_hearing_listener_checked,
    BardPerformanceEngine, LegacyResultExt, ListenerFilter, OptionErrExt, PerformerRequirement,
    RefreshContext, INSPIRE_GREATNESS_SPEC,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::{BodyImmunity, ClassPlay};
use std::collections::BTreeMap;

pub(crate) use pcgen_engine_core::play_queries::bard_greatness::active;

const TEMPORARY_SOURCE: &str = "Inspire Greatness";

const GREATNESS_PERFORMER_REQ: PerformerRequirement = PerformerRequirement::CapablePhysical {
    missing_err: "Register self",
    incapacitated_err: "A capable physical performer is required",
};

const GREATNESS_LISTENER_FILTER: ListenerFilter = ListenerFilter {
    require_conscious: true,
    require_ally: true,
    max_distance_feet: Some(30),
    unknown_err: "Unknown ally",
    ineligible_err: "Choose hearing willing allies within 30 feet and two valid d10 rolls",
};

impl Engine {
    pub fn stop_hearing_greatness_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        stop_hearing_in_group_checked(
            &mut state.bard.greatness,
            target,
            now,
            "Target is not an Inspire Greatness listener",
            |p| (p.linger_seconds, &mut p.listeners),
        )?;
        finish_checked(
            state,
            true,
            vec![format!(
                "{target}: hearing ended; existing expiration times are not extended"
            )],
        )
    }

    pub fn stop_hearing_greatness(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        self.stop_hearing_greatness_checked(d, target)
            .map_err(Into::into)
    }

    pub fn record_included_competence_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        attack: i32,
        fortitude: i32,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::invalid_input("Unknown actor"));
        }
        if !(0..=100).contains(&attack) || !(0..=100).contains(&fortitude) {
            return Err(EngineError::invalid_input(
                "Included competence components must be between zero and 100",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .bard
            .attack_competence_included
            .insert(target.into(), attack);
        state
            .bard
            .fortitude_competence_included
            .insert(target.into(), fortitude);
        finish_checked(
            state,
            true,
            vec![format!(
                "{target}: recorded existing competence components, attack {attack}, Fortitude {fortitude}; base totals unchanged"
            )],
        )
    }

    pub fn record_included_competence(
        &self,
        d: &CharacterDraft,
        target: &str,
        attack: i32,
        fortitude: i32,
    ) -> Result<PlayResult, String> {
        self.record_included_competence_checked(d, target, attack, fortitude)
            .map_err(Into::into)
    }

    /// Each willing, hearing target supplies its two bonus d10 results.
    pub fn start_inspire_greatness_checked(
        &self,
        d: &CharacterDraft,
        targets: &BTreeMap<String, [u32; 2]>,
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &INSPIRE_GREATNESS_SPEC,
            None,
            Some(GREATNESS_PERFORMER_REQ),
            deaf_roll,
        )?;
        check_target_limit_checked(
            &INSPIRE_GREATNESS_SPEC,
            started.level,
            targets.len(),
            "Invalid number of Inspire Greatness targets",
        )?;
        let bard = require_actor(&d.class_play, "self", "Register self")?;
        let mut state = d.class_play.clone();
        spend_music_start_checked(d, &mut state)?;
        let mut listeners = BTreeMap::new();
        let mut facts = Vec::new();
        for (target, dice) in targets {
            validate_hearing_listener_checked(
                &d.class_play,
                Some(bard),
                target,
                GREATNESS_LISTENER_FILTER,
            )?;
            if dice.iter().any(|die| !(1..=10).contains(die)) {
                return Err(EngineError::invalid_input(
                    "Choose hearing willing allies within 30 feet and two valid d10 rolls",
                ));
            }
            if started.deafness_spoiled
                || crate::combat::immune(&state, target, BodyImmunity::MindAffecting)
            {
                continue;
            }
            let constitution = if target == "self" {
                *crate::feature_resolution::encounter_stats(d)
                    .get("CON")
                    .ok_data("Constitution unavailable")?
            } else {
                crate::necromancy::score(&state, target, "CON").into_engine()?
            };
            let modifier = (constitution - 10).div_euclid(2);
            let hp = dice
                .iter()
                .map(|die| (i64::from(*die) + i64::from(modifier)).max(1))
                .sum();
            crate::combat::apply_temporary(
                &mut state,
                target,
                TEMPORARY_SOURCE,
                hp,
                u64::MAX,
                &mut facts,
            )
            .into_engine()?;
            listeners.insert(target.clone(), None);
        }
        consume_daily_music_use(&mut state, started.spent);
        if !started.deafness_spoiled {
            state
                .bard
                .greatness
                .push(pcgen_core::bard::GreatnessPerformance {
                    linger_seconds: started.linger_seconds,
                    performing: true,
                    listeners,
                });
        }
        facts.push(if started.deafness_spoiled {
            "Deafness spoiled Inspire Greatness; daily use spent.".into()
        } else {
            "Inspire Greatness begun: two bonus Hit Dice, +2 competence to attacks, +1 competence to Fortitude.".into()
        });
        finish_checked(state, !started.deafness_spoiled, facts)
    }

    pub fn start_inspire_greatness(
        &self,
        d: &CharacterDraft,
        targets: &BTreeMap<String, [u32; 2]>,
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_inspire_greatness_checked(d, targets, deaf_roll)
            .map_err(Into::into)
    }

    pub fn stop_inspire_greatness_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        stop_performance_checked(
            &mut state.bard.greatness,
            now,
            "No active Inspire Greatness",
            |p| (&mut p.performing, p.linger_seconds, &mut p.listeners),
        )?;
        finish_checked(
            state,
            true,
            vec![
                "Inspire Greatness stopped; benefits linger for each performance's recorded duration.".into(),
            ],
        )
    }

    pub fn stop_inspire_greatness(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.stop_inspire_greatness_checked(d).map_err(Into::into)
    }
}

pub(crate) fn attack_delta(state: &ClassPlay, target: &str) -> i32 {
    if active(state, target) {
        (2 - state
            .bard
            .attack_competence_included
            .get(target)
            .copied()
            .unwrap_or(0)
            .max(0))
        .max(0)
    } else {
        0
    }
}

pub(crate) fn fortitude_delta(state: &ClassPlay, target: &str) -> i32 {
    if active(state, target) {
        let competence = if target == "self" {
            state
                .martial_stealth
                .scout_battle_competence
                .unwrap_or_else(|| {
                    state
                        .bard
                        .fortitude_competence_included
                        .get(target)
                        .copied()
                        .unwrap_or(0)
                })
        } else {
            state
                .bard
                .fortitude_competence_included
                .get(target)
                .copied()
                .unwrap_or(0)
        };
        (1 - competence.max(0)).max(0)
    } else {
        0
    }
}

impl Engine {
    /// Bonus Hit Dice apply to HD-dependent effects, never to class levels,
    /// skill points, base attack progression, or level advancement.
    pub fn inspired_hit_dice_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        base: u32,
    ) -> EngineResult<u32> {
        base.checked_add(if active(&d.class_play, target) { 2 } else { 0 })
            .ok_overflow("Hit Dice overflow")
    }

    pub fn inspired_hit_dice(
        &self,
        d: &CharacterDraft,
        target: &str,
        base: u32,
    ) -> Result<u32, String> {
        self.inspired_hit_dice_checked(d, target, base)
            .map_err(Into::into)
    }
}

pub(crate) fn refresh_with_context(state: &mut ClassPlay, ctx: &RefreshContext) {
    refresh_lingering_performances(ctx, &mut state.bard.greatness, false, |p| {
        (&mut p.performing, p.linger_seconds, &mut p.listeners)
    });
    let recipients: Vec<String> = state
        .combat
        .combat_state
        .temporary
        .iter()
        .filter(|(_, sources)| sources.contains_key(TEMPORARY_SOURCE))
        .map(|(target, _)| target.clone())
        .collect();
    for target in recipients {
        if !active(state, &target) {
            if let Some(entry) = state
                .combat
                .combat_state
                .temporary
                .get_mut(&target)
                .and_then(|sources| sources.remove(TEMPORARY_SOURCE))
            {
                if let Some(hp) = state.scene.health.get_mut(&target) {
                    hp.temporary = (hp.temporary - entry.remaining).max(0);
                }
            }
        }
    }
}
