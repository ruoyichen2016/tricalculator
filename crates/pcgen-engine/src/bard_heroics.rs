//! Inspire Heroics; source: https://www.d20srd.org/srd/classes/bard.htm#inspireHeroics
use crate::{CharacterDraft, Engine};
use pcgen_core::{
    bard::{HeroicsListener, HeroicsPerformance},
    class_play::{BodyImmunity, ClassPlay},
};

impl Engine {
    /// Hearing is confirmed by the caller; this cannot add a new chosen target.
    pub fn resume_hearing_heroics(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Unknown listener")?;
        let bard = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if actor.dead
            || actor.unconscious
            || bard.dead
            || bard.unconscious
            || (target != "self" && !actor.allied)
            || crate::combat::deafened(&d.class_play, target)
        {
            return Err("The selected listener must be a conscious hearing ally".into());
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let listener = state
            .bard
            .heroics
            .iter_mut()
            .find(|p| p.performing)
            .and_then(|p| p.listeners.get_mut(target))
            .ok_or("Target was not selected for the current performance")?;
        if let Some(until) = listener.expires {
            if until <= now || listener.ready_at > now {
                listener.ready_at = now.checked_add(6).ok_or("Time overflow")?;
            }
            listener.expires = None;
        }
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{target}: hearing resumed; expired benefits require a new full round"
            )],
        )
    }

    /// Record loss of hearing due to distance, silence, or other scene facts.
    /// Repeating this transition never extends an existing deadline.
    pub fn stop_hearing_heroics(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let mut found = false;
        for performance in &mut state.bard.heroics {
            if let Some(listener) = performance.listeners.get_mut(target) {
                found = true;
                if listener.expires.is_none() {
                    listener.expires = Some(if now < listener.ready_at {
                        now
                    } else {
                        now.checked_add(performance.linger_seconds)
                            .ok_or("Time overflow")?
                    });
                }
            }
        }
        if !found {
            return Err("Target is not an Inspire Heroics listener".into());
        }
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{target}: hearing ended; only established benefits linger"
            )],
        )
    }

    /// Selected creatures are explicitly confirmed willing and able to hear.
    pub fn start_inspire_heroics(
        &self,
        d: &CharacterDraft,
        targets: &[String],
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let level = self.bardic_music_progression_level(d);
        if level < 15 || !self.bard_perform_qualification(d, None, 18.0)? {
            return Err("Inspire Heroics requires Bard 15 and eighteen Perform ranks".into());
        }
        if crate::bard::music_performing(d) {
            return Err("Stop the current performance first".into());
        }
        let bard = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if crate::bard::performer_incapacitated(&d.class_play) {
            return Err("A capable physical performer is required".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let ready_at = now.checked_add(6).ok_or("Time overflow")?;
        let mut listeners = std::collections::BTreeMap::new();
        for id in targets {
            crate::monk_actions::require_same_plane(&d.class_play, "self", id)?;
            let target = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or("Unknown listener")?;
            if target.dead
                || target.unconscious
                || (id != "self" && !target.allied)
                || crate::targeting::distance(bard, target) > 30
                || crate::combat::deafened(&d.class_play, id)
            {
                return Err("Choose willing hearing allies within 30 feet".into());
            }
            listeners.insert(
                id.clone(),
                HeroicsListener {
                    ready_at,
                    expires: None,
                },
            );
        }
        if listeners.is_empty() || listeners.len() as u32 > 1 + (level - 15) / 3 {
            return Err("Selected listeners exceed the level-based limit or are empty".into());
        }
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("bardic_music")
            .copied()
            .unwrap_or(0);
        if spent >= self.bardic_music_daily_limit(d) {
            return Err("No bardic music uses remain".into());
        }
        let failed = if crate::combat::deafened(&d.class_play, "self") {
            deaf_roll
                .filter(|n| (1..=100).contains(n))
                .ok_or("Supply a percentile roll for deaf performance")?
                <= 20
        } else {
            false
        };
        let mut state = d.class_play.clone();
        crate::bard::spend_music_start(d, &mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        if !failed {
            state.bard.heroics.push(HeroicsPerformance {
                linger_seconds: self.bardic_music_linger_seconds(d),
                performing: true,
                listeners,
            });
        }
        crate::feature_resolution::finish(
            state,
            !failed,
            vec![if failed {
                "Deafness spoiled Inspire Heroics; the daily use is spent.".into()
            } else {
                "Inspire Heroics started; benefits begin after a full round of hearing.".into()
            }],
        )
    }
    pub fn stop_inspire_heroics(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        if !state.bard.heroics.iter().any(|p| p.performing) {
            return Err("No active Inspire Heroics performance".into());
        }
        let now = state.scene.encounter.seconds;
        for performance in &mut state.bard.heroics {
            if performance.performing {
                performance.performing = false;
                for listener in performance.listeners.values_mut() {
                    if listener.expires.is_none() {
                        listener.expires = Some(if now < listener.ready_at {
                            now
                        } else {
                            now.checked_add(performance.linger_seconds)
                                .ok_or("Time overflow")?
                        });
                    }
                }
            }
        }
        crate::feature_resolution::finish(state,true,vec!["Inspire Heroics stopped; established benefits linger for each performance's recorded duration.".into()])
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

pub(crate) fn refresh(state: &mut ClassPlay) {
    let now = state.scene.encounter.seconds;
    let unable = crate::bard::performer_incapacitated(state);
    let deaf: std::collections::BTreeSet<String> = state
        .scene
        .actors
        .keys()
        .filter(|id| {
            crate::combat::deafened(state, id)
                || crate::monk_actions::require_same_plane(state, "self", id).is_err()
        })
        .cloned()
        .collect();
    for performance in &mut state.bard.heroics {
        if unable {
            performance.performing = false;
        }
        for (target, listener) in &mut performance.listeners {
            if listener.expires.is_none() && (!performance.performing || deaf.contains(target)) {
                listener.expires = Some(if now < listener.ready_at {
                    now
                } else {
                    now.saturating_add(performance.linger_seconds)
                });
            }
        }
        // Retain selected slots during performance so losing hearing cannot
        // free a slot for a different creature or erase rejoining eligibility.
        if !performance.performing {
            performance
                .listeners
                .retain(|_, l| l.expires.is_none_or(|until| until > now));
        }
    }
    state
        .bard
        .heroics
        .retain(|p| p.performing || !p.listeners.is_empty());
}
