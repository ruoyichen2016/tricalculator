//! Complete Adventurer p.8: Ghost Strike lasts through the next turn, not a fixed timer.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::{ClassPlay, EncounterPlane};
use pcgen_core::tactics::{NinjaGhostEffect, NinjaGhostMode};
pub(crate) use pcgen_engine_core::play_queries::ninja_ghost::invisible;

/// Invisibility needs no materialization geometry. Ethereal returns do.
pub(crate) fn refresh_invisible_step(state: &mut ClassPlay) {
    if state
        .combat
        .tactics
        .ninja_ghost_effect
        .as_ref()
        .is_some_and(|effect| {
            effect.mode == NinjaGhostMode::InvisibleStep
                && effect.expires <= state.scene.encounter.seconds
        })
    {
        state.combat.tactics.ninja_ghost_effect = None;
        state.combat.tactics.ninja_observers.clear();
    }
    if state
        .combat
        .tactics
        .ninja_ki_dodge
        .as_ref()
        .is_some_and(|effect| effect.expires <= state.scene.encounter.seconds)
    {
        state.combat.tactics.ninja_ki_dodge = None;
    }
}

pub(crate) fn invisible_melee_terms(
    d: &CharacterDraft,
    target: &str,
) -> Result<(i32, i32, bool), String> {
    invisible_attack_terms(d, target, true)
}
pub(crate) fn invisible_ranged_terms(
    d: &CharacterDraft,
    target: &str,
) -> Result<(i32, i32, bool), String> {
    invisible_attack_terms(d, target, false)
}
fn invisible_attack_terms(
    d: &CharacterDraft,
    target: &str,
    melee: bool,
) -> Result<(i32, i32, bool), String> {
    if !invisible(&d.class_play) || crate::combat::blinded(&d.class_play, target) {
        return Ok((0, 0, false));
    }
    let observer=d.class_play.combat.tactics.ninja_observers.get(target)
        .filter(|facts|facts.recorded_at==d.class_play.scene.encounter.seconds)
        .ok_or("Record current target perception, Blind-Fight, Uncanny Dodge and included dodge AC before attacking invisibly")?;
    if observer.sees_ninja
        || observer.nonsighted
        || crate::combat::condition(&d.class_play, target, "blind")
        || crate::combat::condition(&d.class_play, target, "blinded")
        || melee && observer.blind_fight
    {
        return Ok((0, 0, false));
    }
    let denied = !observer.uncanny_dodge;
    let dex = if denied
        && !crate::combat::condition(&d.class_play, target, "stunned")
        && !crate::combat::helpless(&d.class_play, target)
    {
        (crate::necromancy::score(&d.class_play, target, "DEX")? - 10)
            .div_euclid(2)
            .max(0)
    } else {
        0
    };
    Ok((
        2,
        if denied {
            -dex - observer.dodge_bonus
        } else {
            0
        },
        denied,
    ))
}

pub(crate) fn strike_active(state: &ClassPlay) -> bool {
    !state.combat.tactics.ninja_ki_suppressed
        && state
            .combat
            .tactics
            .ninja_ghost_strike
            .as_ref()
            .is_some_and(|effect| state.combat.tactics.ninja_turn <= effect.last_turn)
}
pub(crate) fn require_attack_plane(state: &ClassPlay, target: &str) -> Result<(), String> {
    let from = crate::monk_actions::actor_plane(state, "self");
    let to = crate::monk_actions::actor_plane(state, target);
    if from == to
        || strike_active(state)
            && matches!(
                (from, to),
                (EncounterPlane::Material, EncounterPlane::Ethereal)
                    | (EncounterPlane::Ethereal, EncounterPlane::Material)
            )
    {
        Ok(())
    } else {
        Err("Physical attack cannot cross planes without an active Ghost Strike".into())
    }
}
pub(crate) fn consume_strike(state: &mut ClassPlay, facts: &mut Vec<String>) {
    let active = strike_active(state);
    if state.combat.tactics.ninja_ghost_strike.take().is_some() {
        facts.push(if active {
            "Ghost Strike consumed by this attack, including on a miss: treat incorporeal/ethereal targets as corporeal and permit Material/Ethereal physical strikes. Other immunities and damage reduction remain.".into()
        } else {"Pending Ghost Strike consumed by the next attack while expired or suppressed; no benefit.".into()});
    }
}
#[derive(Debug, Clone, Copy)]
pub struct NinjaObserverRequest<'a> {
    pub target: &'a str,
    pub source: &'a str,
    pub sees_ninja: bool,
    pub nonsighted: bool,
    pub blind_fight: bool,
    pub uncanny_dodge: bool,
    pub dodge_bonus: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct EndNinjaGhostRequest<'a> {
    pub standard_available: bool,
    pub x: i32,
    pub y: i32,
    pub open_space: bool,
    pub nearest_if_shunted: bool,
    pub dice: &'a [u32],
    pub massive_roll: Option<u32>,
}

impl Engine {
    pub fn record_ninja_observer(
        &self,
        d: &CharacterDraft,
        req: NinjaObserverRequest<'_>,
    ) -> Result<PlayResult, String> {
        let NinjaObserverRequest {
            target,
            source,
            sees_ninja,
            nonsighted,
            blind_fight,
            uncanny_dodge,
            dodge_bonus,
        } = req;
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || source.trim().is_empty()
            || source.len() > 4000
            || !(0..=100).contains(&dodge_bonus)
        {
            return Err("Supply another registered actor, a perception/defense source and included dodge AC 0-100".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.ninja_observers.insert(
            target.into(),
            pcgen_core::tactics::NinjaObserverFacts {
                recorded_at: state.scene.encounter.seconds,
                source: source.into(),
                sees_ninja,
                nonsighted,
                blind_fight,
                uncanny_dodge,
                dodge_bonus,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Current invisible-melee observer facts recorded for {target}; refresh when senses or defenses change, and after encounter time advances. These facts do not grant perception powers or feats.")]).map_err(Into::into)
    }
    pub fn ninja_ethereal_move(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        path_feet: u32,
        move_available: bool,
        no_ethereal_barrier: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let effect = d
            .class_play
            .combat
            .tactics
            .ninja_ghost_effect
            .as_ref()
            .ok_or("Activate an ethereal Ninja ghost power")?;
        if effect.mode == NinjaGhostMode::InvisibleStep || !move_available || !no_ethereal_barrier {
            return Err("Ethereal movement requires an available move action and a path free of force/abjuration and other ethereal barriers".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "bound", "immobilized"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || crate::bard::fascinated(d, "self")
        {
            return Err("The ethereal ninja cannot move under the recorded conditions".into());
        }
        let direct = crate::monk_actions::step_distance(actor.x, actor.y, x, y);
        if x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
            || path_feet == 0
            || !path_feet.is_multiple_of(5)
            || u64::from(path_feet) < direct
        {
            return Err("Supply a positive five-foot-grid path at least as long as the destination displacement".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Normal land speed unavailable")?;
        if u64::from(path_feet) * 2 > u64::from(speed) {
            return Err("Ethereal movement is limited to half normal speed per move action".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
        let actor = state.scene.actors.get_mut("self").ok_or("Register self")?;
        actor.x = x;
        actor.y = y;
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("Ethereal move: {path_feet} feet to ({x},{y}), normal speed {speed} feet, half-speed movement cost. Material solids and creatures do not obstruct this path; ethereal barriers still do. This entry covers horizontal grid travel; altitude remains outside the scene model.")]).map_err(Into::into)
    }
    pub fn ninja_ethereal_perception(
        &self,
        d: &CharacterDraft,
        target: &str,
        ordinary_sight: bool,
        ordinary_hearing: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let effect = d
            .class_play
            .combat
            .tactics
            .ninja_ghost_effect
            .as_ref()
            .ok_or("Activate an ethereal Ninja ghost power")?;
        if effect.mode == NinjaGhostMode::InvisibleStep {
            return Err("Invisible Step does not grant ethereal senses".into());
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the observed actor")?;
        let plane = crate::monk_actions::actor_plane(&d.class_play, target);
        let distance = crate::targeting::distance(observer, actor);
        let within = plane == EncounterPlane::Ethereal || distance <= 60;
        let conscious = !observer.dead && !observer.unconscious;
        let sight = conscious
            && within
            && ordinary_sight
            && !["blind", "blinded"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let hearing = conscious
            && within
            && ordinary_hearing
            && !crate::combat::condition(&d.class_play, "self", "deafened")
            && !crate::combat::condition(&d.class_play, "self", "silenced")
            && !crate::combat::condition(&d.class_play, target, "silenced");
        crate::feature_resolution::finish(d.class_play.clone(),sight||hearing,vec![format!("Ethereal perception of {target}: plane {plane:?}, distance {distance} feet; sight {sight}, hearing {hearing}. Material sight and hearing stop at sixty feet; ordinary detection, lighting, hiding and other sensory limits still apply. Perception does not grant a Material attack or spell target.")]).map_err(Into::into)
    }
    pub fn activate_ninja_ghost(
        &self,
        d: &CharacterDraft,
        mode: NinjaGhostMode,
        own_action: bool,
        action_available: bool,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Ninja");
        crate::combat::require_attention(d)?;
        let required = match mode {
            NinjaGhostMode::InvisibleStep => 2,
            NinjaGhostMode::EtherealStep => 10,
            NinjaGhostMode::GhostWalk => 20,
        };
        if level < required
            || d.class_play.combat.tactics.ninja_ki_suppressed
            || !own_action
            || !action_available
        {
            return Err(format!("This ghost power requires Ninja {required}, unsuppressed ki and the available action on the ninja's own turn"));
        }
        let mut state = d.class_play.clone();
        refresh_invisible_step(&mut state);
        if state.martial_stealth.empty_body.is_some()
            || state.combat.tactics.ninja_ghost_effect.is_some()
        {
            return Err("Resolve the existing ethereal/ghost effect first".into());
        }
        let ethereal = mode != NinjaGhostMode::InvisibleStep;
        if ethereal
            && (crate::monk_actions::actor_plane(&d.class_play, "self") != EncounterPlane::Material
                || crate::combat::condition(&d.class_play, "self", "dimensional_anchor"))
        {
            return Err(
                "Ethereal entry requires the Material Plane and no Dimensional Anchor".into(),
            );
        }
        if mode != NinjaGhostMode::GhostWalk
            && d.class_play.combat.tactics.reactive_actions.is_none()
            && (d.class_play.combat.tactics.ninja_next_swift > d.class_play.scene.encounter.seconds
                || d.class_play.combat.tactics.spellthief_next_swift
                    > d.class_play.scene.encounter.seconds)
        {
            return Err("The recorded Ninja swift action is not yet available".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The ninja cannot act".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !crate::ninja::unarmored_light(d, &snapshot.equipment) {
            return Err("Ki requires no armor and a light load".into());
        }
        let cap =
            crate::ninja_ki::capacity(d, *snapshot.stats.get("WIS").ok_or("Wisdom unavailable")?);
        let cost = if mode == NinjaGhostMode::GhostWalk {
            2
        } else {
            1
        };
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("ninja_ki")
            .copied()
            .unwrap_or(0);
        let total = spent
            .checked_add(cost)
            .filter(|total| *total <= cap)
            .ok_or("Insufficient daily Ninja ki uses")?;
        let duration = if mode == NinjaGhostMode::GhostWalk {
            u64::from(level) * 6
        } else {
            6
        };
        if mode == NinjaGhostMode::GhostWalk {
            crate::native_charge::require_ordinary_action(d)?;
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(duration)
            .ok_or("Time overflow")?;
        state.scene.resources.daily.insert("ninja_ki".into(), total);
        state.combat.tactics.ninja_ghost_effect = Some(NinjaGhostEffect { mode, expires });
        state.combat.tactics.ninja_observers.clear();
        if mode != NinjaGhostMode::GhostWalk {
            if state.combat.tactics.reactive_actions.is_some() {
                crate::reactive_actions::spend_swift(&mut state)?;
            }
            state.combat.tactics.ninja_next_swift = expires;
        }
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("{mode:?}: {cost} ki uses spent; {} action without opportunity attacks; expires at second {expires}. Ethereal powers carry equipment and require resolved materialization on return.",if mode==NinjaGhostMode::GhostWalk {"standard"} else {"swift"})]).map_err(Into::into)
    }
    /// Explicit open-space facts cover walls and terrain absent from the 2D scene.
    pub fn end_ninja_ghost(
        &self,
        d: &CharacterDraft,
        req: EndNinjaGhostRequest<'_>,
    ) -> Result<PlayResult, String> {
        let EndNinjaGhostRequest {
            standard_available,
            x,
            y,
            open_space,
            nearest_if_shunted,
            dice,
            massive_roll,
        } = req;
        let effect = d
            .class_play
            .combat
            .tactics
            .ninja_ghost_effect
            .as_ref()
            .ok_or("No Ninja ghost effect")?;
        let due = effect.expires <= d.class_play.scene.encounter.seconds
            || d.class_play.combat.tactics.ninja_ki_suppressed;
        if !due {
            if effect.mode != NinjaGhostMode::GhostWalk || !standard_available {
                return Err(
                    "Only Ghost Walk may be dismissed early, using a standard action".into(),
                );
            }
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
            crate::native_charge::require_ordinary_action(d)?;
            let actor = d
                .class_play
                .scene
                .actors
                .get("self")
                .ok_or("Register self")?;
            if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
                return Err("The ninja cannot dismiss the effect".into());
            }
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let distance = crate::monk_actions::step_distance(actor.x, actor.y, x, y);
        if effect.mode == NinjaGhostMode::InvisibleStep {
            if distance != 0 || !dice.is_empty() {
                return Err("Invisible Ghost Step does not move or shunt the ninja".into());
            }
        } else {
            if !open_space || x.unsigned_abs() > 10000 || y.unsigned_abs() > 10000 {
                return Err("Confirm an open Material return space within the scene".into());
            }
            if crate::monk_actions::material_space_occupied(&d.class_play, x, y, actor.space) {
                return Err("Material return space is occupied".into());
            }
            if distance > 0 && !nearest_if_shunted {
                return Err(
                    "Confirm the original space is obstructed and this is the nearest open space"
                        .into(),
                );
            }
            if dice.len() as u64 != distance / 5 || dice.iter().any(|die| !(1..=6).contains(die)) {
                return Err("Supply one d6 per five feet actually shunted".into());
            }
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.ninja_ghost_effect = None;
        if !due {
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        state.combat.tactics.ninja_observers.clear();
        let actor = state.scene.actors.get_mut("self").ok_or("Register self")?;
        actor.x = x;
        actor.y = y;
        let mut facts = vec![format!(
            "{:?} ended; no ki refund; return distance {distance} feet.",
            effect.mode
        )];
        if distance > 0 {
            let damage = dice.iter().map(|die| i64::from(*die)).sum();
            let fort =
                self.effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Fortitude)?;
            crate::encounter_health::apply_damage(
                self,
                d,
                &mut state,
                crate::encounter_health::DamagePacket {
                    target: "self",
                    damage,
                    massive: massive_roll,
                    fort,
                },
                &mut facts,
            )?;
        }
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state, true, facts).map_err(Into::into)
    }
    pub fn begin_ninja_turn(&self, d: &CharacterDraft, id: &str) -> Result<PlayResult, String> {
        if d.level_in_class("Ninja") == 0
            || id.trim().is_empty()
            || id.len() > 200
            || d.class_play.combat.tactics.ninja_turn_ids.contains(id)
            || d.class_play.combat.tactics.ninja_turn_open
        {
            return Err("Supply a new actual Ninja turn ID after closing the previous turn".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.ninja_turn = state
            .combat
            .tactics
            .ninja_turn
            .checked_add(1)
            .ok_or("Turn counter overflow")?;
        state.combat.tactics.ninja_turn_open = true;
        state.combat.tactics.ninja_turn_ids.insert(id.into());
        crate::feature_resolution::finish(state,true,vec![format!("Ninja turn {id} begins; turn boundaries track Ghost Strike duration independently of encounter seconds.")]).map_err(Into::into)
    }
    pub fn end_ninja_turn(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        if !d.class_play.combat.tactics.ninja_turn_open {
            return Err("No open Ninja turn".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.ninja_turn_open = false;
        let expired = state
            .combat
            .tactics
            .ninja_ghost_strike
            .as_ref()
            .is_some_and(|effect| state.combat.tactics.ninja_turn >= effect.last_turn);
        if expired {
            state.combat.tactics.ninja_ghost_strike = None;
        }
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Ninja turn ends; unused Ghost Strike expired: {expired}."
            )],
        )
        .map_err(Into::into)
    }
    pub fn activate_ninja_ghost_strike(
        &self,
        d: &CharacterDraft,
        move_available: bool,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::combat::require_attention(d)?;
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Ninja") < 8
            || d.class_play.combat.tactics.ninja_ki_suppressed
            || !d.class_play.combat.tactics.ninja_turn_open
            || !move_available
        {
            return Err("Ghost Strike requires Ninja 8, unsuppressed ki and an available move action on a recorded own turn".into());
        }
        if d.class_play.combat.tactics.ninja_ghost_strike.is_some() {
            return Err("Resolve the pending Ghost Strike before activating another".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The ninja cannot act".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !crate::ninja::unarmored_light(d, &snapshot.equipment) {
            return Err("Ki requires no armor and a light load".into());
        }
        let cap =
            crate::ninja_ki::capacity(d, *snapshot.stats.get("WIS").ok_or("Wisdom unavailable")?);
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("ninja_ki")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err("No daily Ninja ki uses remain".into());
        }
        let mut state = d.class_play.clone();
        state.scene.resources.daily.insert(
            "ninja_ki".into(),
            spent.checked_add(1).ok_or("Ki use overflow")?,
        );
        crate::reactive_actions::spend_move_action(&mut state)?;
        state.combat.tactics.ninja_ghost_strike = Some(pcgen_core::tactics::NinjaGhostStrike {
            last_turn: state
                .combat
                .tactics
                .ninja_turn
                .checked_add(1)
                .ok_or("Turn counter overflow")?,
        });
        crate::feature_resolution::finish(state,true,vec!["Ghost Strike: move action, no opportunity attack, one ki use spent; affects the next attack before the end of the next own turn.".into()]).map_err(Into::into)
    }
    /// Close the same next-attack window when the attack occurs outside native melee.
    /// The external resolver remains responsible for attack rolls and target defenses.
    pub fn consume_external_ninja_ghost_strike(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err("Register the attack target".into());
        }
        require_attack_plane(&d.class_play, target)?;
        let mut state = d.class_play.clone();
        let mut facts = vec![format!(
            "External attack against {target}; resolve its attack and damage separately."
        )];
        consume_strike(&mut state, &mut facts);
        crate::feature_resolution::finish(state, true, facts).map_err(Into::into)
    }
}
