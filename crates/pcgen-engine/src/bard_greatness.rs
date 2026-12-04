//! Inspire Greatness: https://www.d20srd.org/srd/classes/bard.htm#inspireGreatness
use crate::{CharacterDraft, Engine};
use pcgen_core::class_play::{BodyImmunity, ClassPlay};
const TEMPORARY_SOURCE: &str = "Inspire Greatness";

impl Engine {
    pub fn stop_hearing_greatness(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let mut found = false;
        for performance in &mut state.bard.greatness {
            let until = now
                .checked_add(performance.linger_seconds)
                .ok_or("Time overflow")?;
            if let Some(expiry) = performance.listeners.get_mut(target) {
                found = true;
                if expiry.is_none() {
                    *expiry = Some(until);
                }
            }
        }
        if !found {
            return Err("Target is not an Inspire Greatness listener".into());
        }
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{target}: hearing ended; existing expiration times are not extended"
            )],
        )
    }

    pub fn record_included_competence(
        &self,
        d: &CharacterDraft,
        target: &str,
        attack: i32,
        fortitude: i32,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err("Unknown actor".into());
        }
        if !(0..=100).contains(&attack) || !(0..=100).contains(&fortitude) {
            return Err("Included competence components must be between zero and 100".into());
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
        crate::feature_resolution::finish(state,true,vec![format!(
            "{target}: recorded existing competence components, attack {attack}, Fortitude {fortitude}; base totals unchanged")])
    }

    /// Each willing, hearing target supplies its two bonus d10 results.
    pub fn start_inspire_greatness(
        &self,
        d: &CharacterDraft,
        targets: &std::collections::BTreeMap<String, [u32; 2]>,
        deaf_roll: Option<u32>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let level = self.bardic_music_progression_level(d);
        if level < 9 || !self.bard_perform_qualification(d, None, 12.0)? {
            return Err("Inspire Greatness requires Bard 9 and twelve Perform ranks".into());
        }
        if crate::bard::music_performing(d) {
            return Err("Stop the current performance first".into());
        }
        if targets.is_empty() || targets.len() as u32 > 1 + (level - 9) / 3 {
            return Err("Invalid number of Inspire Greatness targets".into());
        }
        let bard = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if crate::bard::performer_incapacitated(&d.class_play) {
            return Err("A capable physical performer is required".into());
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
        let mut listeners = std::collections::BTreeMap::new();
        let mut facts = Vec::new();
        for (target, dice) in targets {
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            let actor = state.scene.actors.get(target).ok_or("Unknown ally")?;
            if actor.dead
                || actor.unconscious
                || (target != "self" && !actor.allied)
                || crate::targeting::distance(bard, actor) > 30
                || crate::combat::deafened(&state, target)
                || dice.iter().any(|die| !(1..=10).contains(die))
            {
                return Err(
                    "Choose hearing willing allies within 30 feet and two valid d10 rolls".into(),
                );
            }
            if failed || crate::combat::immune(&state, target, BodyImmunity::MindAffecting) {
                continue;
            }
            let constitution = if target == "self" {
                *crate::feature_resolution::encounter_stats(d)
                    .get("CON")
                    .ok_or("Constitution unavailable")?
            } else {
                crate::necromancy::score(&state, target, "CON")?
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
            )?;
            listeners.insert(target.clone(), None);
        }
        state
            .scene
            .resources
            .daily
            .insert("bardic_music".into(), spent + 1);
        if !failed {
            state
                .bard
                .greatness
                .push(pcgen_core::bard::GreatnessPerformance {
                    linger_seconds: self.bardic_music_linger_seconds(d),
                    performing: true,
                    listeners,
                });
        }
        facts.push(if failed {"Deafness spoiled Inspire Greatness; daily use spent.".into()} else {"Inspire Greatness begun: two bonus Hit Dice, +2 competence to attacks, +1 competence to Fortitude.".into()});
        crate::feature_resolution::finish(state, !failed, facts)
    }

    pub fn stop_inspire_greatness(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        if !state.bard.greatness.iter().any(|p| p.performing) {
            return Err("No active Inspire Greatness".into());
        }
        for p in &mut state.bard.greatness {
            p.performing = false;
        }
        crate::feature_resolution::finish(state,true,vec!["Inspire Greatness stopped; benefits linger for each performance's recorded duration.".into()])
    }
}

pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    !crate::combat::immune(state, target, BodyImmunity::MindAffecting)
        && state.bard.greatness.iter().any(|p| {
            p.listeners.get(target).is_some_and(|until| {
                until.map_or(p.performing, |n| n > state.scene.encounter.seconds)
            })
        })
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
    pub fn inspired_hit_dice(
        &self,
        d: &CharacterDraft,
        target: &str,
        base: u32,
    ) -> Result<u32, String> {
        base.checked_add(if active(&d.class_play, target) { 2 } else { 0 })
            .ok_or("Hit Dice overflow".into())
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
    for p in &mut state.bard.greatness {
        if unable {
            p.performing = false;
        }
        for (target, until) in &mut p.listeners {
            if until.is_none() && (!p.performing || deaf.contains(target)) {
                *until = Some(now.saturating_add(p.linger_seconds));
            }
        }
        p.listeners.retain(|_, until| until.is_none_or(|n| n > now));
    }
    state
        .bard
        .greatness
        .retain(|p| p.performing || !p.listeners.is_empty());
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
