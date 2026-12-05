//! Inspire Heroics; source: https://www.d20srd.org/srd/classes/bard.htm#inspireHeroics
use crate::bard::performance::{
    check_target_limit_checked, checked_time_add, commit_music_start_checked, finish_checked,
    refresh_lingering_performances, require_actor, require_performer_eligible_checked,
    require_same_plane_checked, stop_hearing_in_group_checked, stop_performance_checked,
    validate_hearing_listener_checked, BardPerformanceEngine, ListenerFilter, OptionErrExt,
    PerformerRequirement, RefreshContext, INSPIRE_HEROICS_SPEC,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{
    bard::{HeroicsListener, HeroicsPerformance},
    class_play::{BodyImmunity, ClassPlay},
};
use std::collections::BTreeMap;

const HEROICS_PERFORMER_REQ: PerformerRequirement = PerformerRequirement::CapablePhysical {
    missing_err: "Register self first",
    incapacitated_err: "A capable physical performer is required",
};

const HEROICS_LISTENER_FILTER: ListenerFilter = ListenerFilter {
    require_conscious: true,
    require_ally: true,
    max_distance_feet: Some(30),
    unknown_err: "Unknown listener",
    ineligible_err: "Choose willing hearing allies within 30 feet",
};

const HEROICS_RESUME_FILTER: ListenerFilter = ListenerFilter {
    require_conscious: true,
    require_ally: true,
    max_distance_feet: None,
    unknown_err: "Unknown listener",
    ineligible_err: "The selected listener must be a conscious hearing ally",
};

impl Engine {
    /// Hearing is confirmed by the caller; this cannot add a new chosen target.
    pub fn resume_hearing_heroics_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        require_same_plane_checked(&d.class_play, "self", target)?;
        validate_hearing_listener_checked(&d.class_play, None, target, HEROICS_RESUME_FILTER)?;
        require_performer_eligible_checked(
            &d.class_play,
            PerformerRequirement::Conscious {
                missing_err: "Register self first",
                incapacitated_err: "The selected listener must be a conscious hearing ally",
            },
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let listener = state
            .bard
            .heroics
            .iter_mut()
            .find(|p| p.performing)
            .and_then(|p| p.listeners.get_mut(target))
            .ok_rule("Target was not selected for the current performance")?;
        if let Some(until) = listener.expires {
            if until <= now || listener.ready_at > now {
                listener.ready_at = checked_time_add(now, 6, "Time overflow")?;
            }
            listener.expires = None;
        }
        finish_checked(
            state,
            true,
            vec![format!(
                "{target}: hearing resumed; expired benefits require a new full round"
            )],
        )
    }

    pub fn resume_hearing_heroics(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        self.resume_hearing_heroics_checked(d, target)
            .map_err(Into::into)
    }

    /// Record loss of hearing due to distance, silence, or other scene facts.
    /// Repeating this transition never extends an existing deadline.
    pub fn stop_hearing_heroics_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        stop_hearing_in_group_checked(
            &mut state.bard.heroics,
            target,
            now,
            "Target is not an Inspire Heroics listener",
            |p| (p.linger_seconds, &mut p.listeners),
        )?;
        finish_checked(
            state,
            true,
            vec![format!(
                "{target}: hearing ended; only established benefits linger"
            )],
        )
    }

    pub fn stop_hearing_heroics(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        self.stop_hearing_heroics_checked(d, target)
            .map_err(Into::into)
    }

    /// Selected creatures are explicitly confirmed willing and able to hear.
    pub fn start_inspire_heroics_checked(
        &self,
        d: &CharacterDraft,
        targets: &[String],
        deaf_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let started = BardPerformanceEngine::new(self).start_performance_checked(
            d,
            &INSPIRE_HEROICS_SPEC,
            None,
            Some(HEROICS_PERFORMER_REQ),
            deaf_roll,
        )?;
        let bard = require_actor(&d.class_play, "self", "Register self first")?;
        let ready_at = checked_time_add(started.now, 6, "Time overflow")?;
        let mut listeners = BTreeMap::new();
        for id in targets {
            validate_hearing_listener_checked(
                &d.class_play,
                Some(bard),
                id,
                HEROICS_LISTENER_FILTER,
            )?;
            listeners.insert(
                id.clone(),
                HeroicsListener {
                    ready_at,
                    expires: None,
                },
            );
        }
        check_target_limit_checked(
            &INSPIRE_HEROICS_SPEC,
            started.level,
            listeners.len(),
            "Selected listeners exceed the level-based limit or are empty",
        )?;
        let mut state = d.class_play.clone();
        commit_music_start_checked(d, &mut state, &started, true)?;
        if !started.deafness_spoiled {
            state.bard.heroics.push(HeroicsPerformance {
                linger_seconds: started.linger_seconds,
                performing: true,
                listeners,
            });
        }
        finish_checked(
            state,
            !started.deafness_spoiled,
            vec![if started.deafness_spoiled {
                "Deafness spoiled Inspire Heroics; the daily use is spent.".into()
            } else {
                "Inspire Heroics started; benefits begin after a full round of hearing.".into()
            }],
        )
    }

    pub fn start_inspire_heroics(
        &self,
        d: &CharacterDraft,
        targets: &[String],
        deaf_roll: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.start_inspire_heroics_checked(d, targets, deaf_roll)
            .map_err(Into::into)
    }

    pub fn stop_inspire_heroics_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        stop_performance_checked(
            &mut state.bard.heroics,
            now,
            "No active Inspire Heroics performance",
            |p| (&mut p.performing, p.linger_seconds, &mut p.listeners),
        )?;
        finish_checked(
            state,
            true,
            vec![
                "Inspire Heroics stopped; established benefits linger for each performance's recorded duration.".into(),
            ],
        )
    }

    pub fn stop_inspire_heroics(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.stop_inspire_heroics_checked(d).map_err(Into::into)
    }
}

pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    !crate::combat::immune(state, target, BodyImmunity::MindAffecting)
        && state.scene.actors.get(target).is_some_and(|a| !a.dead)
        && state.bard.heroics.iter().any(|p| {
            p.listeners.get(target).is_some_and(|l| {
                l.ready_at <= state.scene.encounter.seconds
                    && l.expires
                        .map_or(p.performing, |until| until > state.scene.encounter.seconds)
            })
        })
}

impl Engine {
    /// Callers supply attack-specific denial of Dexterity to AC.
    pub fn inspire_heroics_ac_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        denied_dexterity: bool,
    ) -> i32 {
        if denied_dexterity
            || crate::confusion_movement::running_denies_dex(&d.class_play, target)
            || crate::combat::condition(&d.class_play, target, "stunned")
            || d.class_play
                .scene
                .actors
                .get(target)
                .is_none_or(|a| a.unconscious)
            || crate::combat::condition(&d.class_play, target, "paralyzed")
            || crate::combat::condition(&d.class_play, target, "helpless")
            || crate::combat::condition(&d.class_play, target, "flat-footed")
        {
            0
        } else if active(&d.class_play, target) {
            4
        } else {
            0
        }
    }
}

pub(crate) fn refresh_with_context(state: &mut ClassPlay, ctx: &RefreshContext) {
    // Retain selected slots during performance so losing hearing cannot
    // free a slot for a different creature or erase rejoining eligibility.
    refresh_lingering_performances(ctx, &mut state.bard.heroics, true, |p| {
        (&mut p.performing, p.linger_seconds, &mut p.listeners)
    });
}
