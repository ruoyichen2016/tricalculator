//! SRD Confusion: close with the caster when a weapon attack is impossible.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::combat::{ConfusionApproach, ConfusionBehavior, ConfusionFlight};

pub(crate) fn running_denies_dex(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
    target == "self"
        && state
            .combat
            .tactics
            .running_defense
            .is_some_and(|(turn, retained)| {
                !retained
                    && state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|ledger| ledger.turn == turn)
            })
}

impl Engine {
    pub fn flee_confusion_caster(
        &self,
        d: &CharacterDraft,
        r: &ConfusionFlight,
    ) -> Result<PlayResult, String> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        if !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err("Require active source-tracked confusion and its current behavior".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Open the actual own turn")?;
        if d.class_play.combat.tactics.confusion_turn
            != Some((turn.turn, ConfusionBehavior::FleeCaster))
        {
            return Err("Running away requires this turn's Flee Caster behavior".into());
        }
        if !r.full_round_available
            || !r.clear_visible_land_path
            || !r.maximum_escape_route
            || !r.endurance_resolved
            || !r.opportunities_resolved
        {
            return Err("Confirm a full round with no five-foot step, a visible clear straight land route at ordinary cost, the fastest available escape, resolved running endurance and resolved/absent opportunities".into());
        }
        if d.class_play
            .combat
            .tactics
            .own_move_actions
            .is_some_and(|(id, count)| id == turn.turn && count > 0)
            || d.class_play.combat.tactics.own_standard_action_turn == Some(turn.turn)
            || crate::native_charge::active(&d.class_play)
            || d.class_play.combat.tactics.lowered_spell_resistance_turn == Some(turn.turn)
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(id, _)| id == turn.turn)
        {
            return Err(
                "A full-round run cannot follow an already recorded move or run on this turn"
                    .into(),
            );
        }
        let caster = crate::combat::confusion_caster(d)?;
        if caster == "self" {
            return Err("Cannot flee from self through this movement operation".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &caster)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let source = d
            .class_play
            .scene
            .actors
            .get(&caster)
            .ok_or("Register the confusion caster")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::blinded(&d.class_play, "self")
            || crate::divine_mind::fatigue_severity(d, "self") > 0
            || [
                "paralyzed",
                "prone",
                "bound",
                "immobilized",
                "dazed",
                "nauseated",
                "entangled",
                "slowed",
                "staggered",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("Recorded conditions prevent this unrestricted straight-line run; use the applicable restricted movement path".into());
        }
        if d.class_play.combat.tactics.riding_mount.is_some() {
            return Err("Mounted escape requires the mount's own movement and action path".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Derived land speed unavailable")?;
        let mut context = d
            .class_play
            .combat
            .land_movement
            .clone()
            .ok_or("Record current armor/load movement facts before running")?;
        // Speed has already been reduced in the snapshot; reuse classification
        // and the run multiplier without applying armor/load slowing twice.
        context.ignores_armor_slowing = true;
        context.ignores_load_slowing = true;
        let run_feat = snapshot
            .active_abilities
            .iter()
            .any(|name| name.eq_ignore_ascii_case("run"));
        let movement = crate::knight_defense::land_movement(
            d,
            &snapshot.equipment,
            speed,
            &context,
            run_feat,
        )?;
        let feet = speed
            .checked_mul(movement.run_multiplier)
            .ok_or("Run distance overflow")?;
        let dx = i64::from(r.x) - i64::from(actor.x);
        let dy = i64::from(r.y) - i64::from(actor.y);
        if feet == 0
            || r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || !(dx == 0 || dy == 0 || dx.abs() == dy.abs())
            || crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y) != u64::from(feet)
        {
            return Err("Use the full derived running distance along an orthogonal or diagonal straight grid line; other paths need separate resolution".into());
        }
        let mut destination = actor.clone();
        destination.x = r.x;
        destination.y = r.y;
        let away_x = i64::from(actor.x) - i64::from(source.x);
        let away_y = i64::from(actor.y) - i64::from(source.y);
        if dx * away_x + dy * away_y < 0
            || crate::targeting::distance(&destination, source)
                <= crate::targeting::distance(actor, source)
        {
            return Err("The escape route must increase distance without initially moving toward the caster".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)?;
        state.combat.tactics.running_defense = Some((turn.turn, run_feat));
        crate::five_foot_step::note_movement(&mut state);
        state.combat.tactics.own_move_actions = Some((turn.turn, 2));
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        let actor = state.scene.actors.get_mut("self").ok_or("Register self")?;
        actor.x = r.x;
        actor.y = r.y;
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("Confusion: fled caster {caster} by running {feet} feet (speed {speed} times {}), full-round action, no five-foot step. Run feat retains Dexterity to AC: {run_feat}; running defense lasts until the next tracked own turn. No withdrawal immunity is granted.",movement.run_multiplier)])
    }
    pub fn approach_confusion_caster(
        &self,
        d: &CharacterDraft,
        r: &ConfusionApproach,
    ) -> Result<PlayResult, String> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        if !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err("Require active source-tracked confusion and its current behavior".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Open the actual own turn")?;
        if d.class_play.combat.tactics.confusion_turn
            != Some((turn.turn, ConfusionBehavior::AttackCaster))
        {
            return Err(
                "Closing with the caster requires this turn's Attack Caster behavior".into(),
            );
        }
        if !r.weapon_attack_impossible
            || !r.move_available
            || !r.clear_land_path
            || !r.opportunities_resolved
        {
            return Err("Confirm that no weapon attack is possible, a movement action is available, the land path is clear and movement opportunities were resolved or absent".into());
        }
        let caster = crate::combat::confusion_caster(d)?;
        if caster == "self" {
            return Err("Cannot close with self; resolve the impossible behavior instead".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &caster)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let source = d
            .class_play
            .scene
            .actors
            .get(&caster)
            .ok_or("Register the confusion caster")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::divine_mind::fatigue_severity(d, "self") > 0
            || [
                "paralyzed",
                "prone",
                "bound",
                "immobilized",
                "dazed",
                "panicked",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("The actor cannot use this ordinary land-movement path under its recorded conditions".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Derived land speed unavailable")?;
        let displacement = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || displacement == 0
            || displacement > u64::from(r.path_feet)
            || r.path_feet > speed
        {
            return Err("Supply bounded land movement with a positive displacement and path length no greater than derived speed".into());
        }
        let mut destination = actor.clone();
        destination.x = r.x;
        destination.y = r.y;
        if crate::targeting::distance(&destination, source)
            >= crate::targeting::distance(actor, source)
        {
            return Err(
                "Confusion closing movement must reduce distance to its actual caster".into(),
            );
        }
        let used = d
            .class_play
            .combat
            .tactics
            .own_move_actions
            .filter(|(id, _)| *id == turn.turn)
            .map_or(0, |(_, used)| used);
        if used >= 2 {
            return Err("Two movement actions are already recorded for this actual turn".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
        crate::five_foot_step::note_movement(&mut state);
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        let actor = state.scene.actors.get_mut("self").ok_or("Register self")?;
        actor.x = r.x;
        actor.y = r.y;
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("Confusion: moved {} feet toward caster {caster} to ({},{}), using one move action and derived land speed {speed}. This is ordinary movement and grants no opportunity immunity or free weapon attack.",r.path_feet,r.x,r.y)])
    }
}
