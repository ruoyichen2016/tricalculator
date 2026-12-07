//! SRD Confusion: close with the caster when a weapon attack is impossible.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::combat::{ConfusionApproach, ConfusionBehavior, ConfusionFlight};
pub(crate) use pcgen_engine_core::play_queries::confusion_movement::running_denies_dex;

impl Engine {
    pub fn flee_confusion_caster(
        &self,
        d: &CharacterDraft,
        r: &ConfusionFlight,
    ) -> EngineResult<PlayResult> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        if !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err(EngineError::rule_failure(
                "Require active source-tracked confusion and its current behavior",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Open the actual own turn"))?;
        if d.class_play.combat.tactics.confusion_turn
            != Some((turn.turn, ConfusionBehavior::FleeCaster))
        {
            return Err(EngineError::rule_failure(
                "Running away requires this turn's Flee Caster behavior",
            ));
        }
        if !r.full_round_available
            || !r.clear_visible_land_path
            || !r.maximum_escape_route
            || !r.endurance_resolved
            || !r.opportunities_resolved
        {
            return Err(EngineError::invalid_input("Confirm a full round with no five-foot step, a visible clear straight land route at ordinary cost, the fastest available escape, resolved running endurance and resolved/absent opportunities"));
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
            return Err(EngineError::rule_failure(
                "A full-round run cannot follow an already recorded move or run on this turn",
            ));
        }
        let caster = crate::combat::confusion_caster(d)?;
        if caster == "self" {
            return Err(EngineError::rule_failure(
                "Cannot flee from self through this movement operation",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &caster)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let source = d
            .class_play
            .scene
            .actors
            .get(&caster)
            .ok_or_else(|| EngineError::missing_evidence("Register the confusion caster"))?;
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
            return Err(EngineError::rule_failure("Recorded conditions prevent this unrestricted straight-line run; use the applicable restricted movement path"));
        }
        if d.class_play.combat.tactics.riding_mount.is_some() {
            return Err(EngineError::rule_failure(
                "Mounted escape requires the mount's own movement and action path",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or_else(|| EngineError::missing_evidence("Derived land speed unavailable"))?;
        let mut context = d.class_play.combat.land_movement.clone().ok_or_else(|| {
            EngineError::missing_evidence("Record current armor/load movement facts before running")
        })?;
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
            .ok_or_else(|| EngineError::overflow("Run distance overflow"))?;
        let dx = i64::from(r.x) - i64::from(actor.x);
        let dy = i64::from(r.y) - i64::from(actor.y);
        if feet == 0
            || r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || !(dx == 0 || dy == 0 || dx.abs() == dy.abs())
            || crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y) != u64::from(feet)
        {
            return Err(EngineError::invalid_input("Use the full derived running distance along an orthogonal or diagonal straight grid line; other paths need separate resolution"));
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
            return Err(EngineError::rule_failure("The escape route must increase distance without initially moving toward the caster"));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        state.combat.tactics.running_defense = Some((turn.turn, run_feat));
        crate::five_foot_step::note_movement(&state, &mut ledger);
        state.combat.tactics.own_move_actions = Some((turn.turn, 2));
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        let actor = state
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        actor.x = r.x;
        actor.y = r.y;
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish_ledger(state, ledger, true, vec![format!("Confusion: fled caster {caster} by running {feet} feet (speed {speed} times {}), full-round action, no five-foot step. Run feat retains Dexterity to AC: {run_feat}; running defense lasts until the next tracked own turn. No withdrawal immunity is granted.", movement.run_multiplier)])
    }
    pub fn approach_confusion_caster(
        &self,
        d: &CharacterDraft,
        r: &ConfusionApproach,
    ) -> EngineResult<PlayResult> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        if !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err(EngineError::rule_failure(
                "Require active source-tracked confusion and its current behavior",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Open the actual own turn"))?;
        if d.class_play.combat.tactics.confusion_turn
            != Some((turn.turn, ConfusionBehavior::AttackCaster))
        {
            return Err(EngineError::rule_failure(
                "Closing with the caster requires this turn's Attack Caster behavior",
            ));
        }
        if !r.weapon_attack_impossible
            || !r.move_available
            || !r.clear_land_path
            || !r.opportunities_resolved
        {
            return Err(EngineError::invalid_input("Confirm that no weapon attack is possible, a movement action is available, the land path is clear and movement opportunities were resolved or absent"));
        }
        let caster = crate::combat::confusion_caster(d)?;
        if caster == "self" {
            return Err(EngineError::rule_failure(
                "Cannot close with self; resolve the impossible behavior instead",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &caster)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let source = d
            .class_play
            .scene
            .actors
            .get(&caster)
            .ok_or_else(|| EngineError::missing_evidence("Register the confusion caster"))?;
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
            return Err(EngineError::rule_failure("The actor cannot use this ordinary land-movement path under its recorded conditions"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or_else(|| EngineError::missing_evidence("Derived land speed unavailable"))?;
        let displacement = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || displacement == 0
            || displacement > u64::from(r.path_feet)
            || r.path_feet > speed
        {
            return Err(EngineError::invalid_input("Supply bounded land movement with a positive displacement and path length no greater than derived speed"));
        }
        let mut destination = actor.clone();
        destination.x = r.x;
        destination.y = r.y;
        if crate::targeting::distance(&destination, source)
            >= crate::targeting::distance(actor, source)
        {
            return Err(EngineError::rule_failure(
                "Confusion closing movement must reduce distance to its actual caster",
            ));
        }
        let used = d
            .class_play
            .combat
            .tactics
            .own_move_actions
            .filter(|(id, _)| *id == turn.turn)
            .map_or(0, |(_, used)| used);
        if used >= 2 {
            return Err(EngineError::rule_failure(
                "Two movement actions are already recorded for this actual turn",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?;
        crate::five_foot_step::note_movement(&state, &mut ledger);
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        let actor = state
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        actor.x = r.x;
        actor.y = r.y;
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish_ledger(state, ledger, true, vec![format!("Confusion: moved {} feet toward caster {caster} to ({},{}), using one move action and derived land speed {speed}. This is ordinary movement and grants no opportunity immunity or free weapon attack.", r.path_feet, r.x, r.y)])
    }
}
