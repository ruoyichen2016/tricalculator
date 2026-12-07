//! SRD Charge and Complete Warrior p.12 Acrobatic Charge.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::tactics::NativeChargeRequest;
pub(crate) use pcgen_engine_core::play_queries::native_charge::active;

/// Ordinary attack actions cannot follow a charge on the same actual own turn.
/// Keep this separate from general capability checks: swift/immediate actions
/// and independently provoked opportunity attacks remain possible.
pub(crate) fn require_attack_action(d: &CharacterDraft) -> EngineResult<()> {
    require_ordinary_action(d)
}
/// An available-action checkbox cannot restore the ordinary actions consumed
/// by a native charge. Call at activation, not delayed effect resolution.
pub(crate) fn require_ordinary_action(d: &CharacterDraft) -> EngineResult<()> {
    if d.class_play
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .is_some_and(|turn| {
            turn.own_turn_open
                && d.class_play.combat.tactics.own_standard_action_turn == Some(turn.turn)
        })
    {
        return Err(EngineError::rule_failure(
            "This turn's recorded standard action is already spent",
        ));
    }
    if active(&d.class_play)
        && d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
    {
        return Err(EngineError::rule_failure("This turn's full-round charge is already spent; no additional standard, move or full-round action"));
    }
    Ok(())
}
pub(crate) fn attack_bonus(d: &CharacterDraft, target: &str) -> i32 {
    if d.class_play
        .combat
        .tactics
        .pending_charge_attack
        .as_ref()
        .is_some_and(|(opponent, turn)| {
            opponent == target
                && d.class_play
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|ledger| ledger.own_turn_open && ledger.turn == *turn)
        })
    {
        2
    } else {
        0
    }
}

impl Engine {
    pub fn native_charge_attack(
        &self,
        d: &CharacterDraft,
        r: &NativeChargeRequest,
    ) -> EngineResult<PlayResult> {
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confused_weapon_target(d, &r.strike.target)?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Open the actual own turn before charging"))?;
        if !r.full_round_available
            || !r.initial_line_of_sight
            || !r.straight_route
            || !r.closest_attack_space
            || !r.destination_clear
            || !r.no_other_obstruction
            || !r.traversal_checks_resolved
            || !r.opportunities_resolved
        {
            return Err(EngineError::invalid_input("Charge requires a full round with no five-foot step, initial sight, a direct route to the nearest clear attack space and resolved traversal/opportunity facts"));
        }
        if active(&d.class_play)
            || d.class_play
                .combat
                .tactics
                .own_move_actions
                .is_some_and(|(id, count)| id == turn.turn && count > 0)
            || d.class_play.combat.tactics.own_standard_action_turn == Some(turn.turn)
            || d.class_play.combat.tactics.lowered_spell_resistance_turn == Some(turn.turn)
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(id, _)| id == turn.turn)
        {
            return Err(EngineError::rule_failure("A recorded move, full-round run, charge or SR-lowering standard action prevents this full-round charge"));
        }
        if d.class_play.combat.tactics.riding_mount.is_some() {
            return Err(EngineError::rule_failure(
                "Mounted charges require their separate mount/lance action path",
            ));
        }
        if d.class_play
            .combat
            .land_movement
            .as_ref()
            .is_some_and(|context| context.load == pcgen_core::movement::LoadCategory::Overloaded)
        {
            return Err(EngineError::rule_failure(
                "An overloaded creature's full-round five-foot movement cannot become a charge",
            ));
        }
        if (r.difficult_terrain || r.allies_blocking) && d.level_in_class("Swashbuckler") < 7 {
            return Err(EngineError::rule_failure(
                "This obstructed charge requires Swashbuckler 7 Acrobatic Charge",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.strike.target)
            .ok_or_else(|| EngineError::missing_evidence("Register the charge target"))?;
        if actor.dead
            || actor.unconscious
            || actor.space != 1
            || actor.touch_reach_feet == 0
            || target.dead
            || target.body == pcgen_core::class_play::TargetBody::Object
            || r.strike.target == "self"
            || crate::divine_mind::fatigue_severity(d, "self") > 0
            || [
                "paralyzed",
                "prone",
                "bound",
                "immobilized",
                "dazed",
                "fascinated",
                "entangled",
                "staggered",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Require a capable five-foot-space charger with positive reach and another target",
            ));
        }
        if crate::combat::blinded(&d.class_play, "self")
            && !self.scout_attack_blindsight(d, &r.strike.target)?
        {
            return Err(EngineError::rule_failure(
                "This charge requires initial sight or functioning native blindsight",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.strike.target)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or_else(|| EngineError::missing_evidence("Derived land speed unavailable"))?;
        let distance = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || distance < 10
            || distance > u64::from(speed) * 2
        {
            return Err(EngineError::invalid_input("Land charge displacement must be at least ten feet and no greater than twice current speed"));
        }
        let mut destination = actor.clone();
        destination.x = r.x;
        destination.y = r.y;
        if crate::targeting::distance(&destination, target) > actor.touch_reach_feet
            || crate::targeting::distance(&destination, target)
                >= crate::targeting::distance(actor, target)
            || i64::from(r.x) >= i64::from(target.x)
                && i64::from(r.x) < i64::from(target.x) + i64::from(target.space)
                && i64::from(r.y) >= i64::from(target.y)
                && i64::from(r.y) < i64::from(target.y) + i64::from(target.space)
        {
            return Err(EngineError::rule_failure("Charge must end closer, outside the target's occupied space and within attack reach"));
        }
        let mut working = d.clone();
        crate::reactive_actions::spend_full_round_action(
            &mut working.class_play,
            &working.encounter_ledger,
        )?;
        crate::targeting::end_turning_on_approach(
            &mut working.class_play,
            "self",
            actor,
            &destination,
        );
        let actor = working
            .class_play
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        actor.x = r.x;
        actor.y = r.y;
        working.class_play.combat.tactics.native_charge_turn = Some(turn.turn);
        crate::five_foot_step::note_movement(&working.class_play, &mut working.encounter_ledger);
        working.class_play.combat.tactics.own_move_actions = Some((turn.turn, 2));
        working.class_play.combat.tactics.pending_charge_attack =
            Some((r.strike.target.clone(), turn.turn));
        crate::feature_resolution::refresh_ledger_aura_state(
            &mut working.class_play,
            &mut working.encounter_ledger,
        );
        let mut outcome = self.weapon_hit(&working, &r.strike, 0)?;
        outcome.facts.insert(0,format!("Land charge moved {distance} feet before one melee attack: +2 attack/confirmation, -2 AC until the next actual own turn. Full-round action; no five-foot step, extra attack or opportunity immunity. Acrobatic exceptions: difficult terrain {}, blocking allies {}.",r.difficult_terrain,r.allies_blocking));
        let mut res = crate::feature_resolution::finish(outcome.state, outcome.hit, outcome.facts)?;
        res.ledger = outcome.ledger;
        Ok(res)
    }
}
