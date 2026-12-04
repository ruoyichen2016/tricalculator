//! SRD Charge and Complete Warrior p.12 Acrobatic Charge.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::ClassPlay, tactics::NativeChargeRequest};

pub(crate) fn active(state: &ClassPlay) -> bool {
    state.combat.tactics.native_charge_turn.is_some_and(|turn| {
        state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|ledger| ledger.turn == turn)
    })
}
/// Ordinary attack actions cannot follow a charge on the same actual own turn.
/// Keep this separate from general capability checks: swift/immediate actions
/// and independently provoked opportunity attacks remain possible.
pub(crate) fn require_attack_action(d: &CharacterDraft) -> Result<(), String> {
    require_ordinary_action(d)
}
/// An available-action checkbox cannot restore the ordinary actions consumed
/// by a native charge. Call at activation, not delayed effect resolution.
pub(crate) fn require_ordinary_action(d: &CharacterDraft) -> Result<(), String> {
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
        return Err("This turn's recorded standard action is already spent".into());
    }
    if active(&d.class_play)
        && d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
    {
        return Err("This turn's full-round charge is already spent; no additional standard, move or full-round action".into());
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
    ) -> Result<PlayResult, String> {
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
            .ok_or("Open the actual own turn before charging")?;
        if !r.full_round_available
            || !r.initial_line_of_sight
            || !r.straight_route
            || !r.closest_attack_space
            || !r.destination_clear
            || !r.no_other_obstruction
            || !r.traversal_checks_resolved
            || !r.opportunities_resolved
        {
            return Err("Charge requires a full round with no five-foot step, initial sight, a direct route to the nearest clear attack space and resolved traversal/opportunity facts".into());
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
            return Err("A recorded move, full-round run, charge or SR-lowering standard action prevents this full-round charge".into());
        }
        if d.class_play.combat.tactics.riding_mount.is_some() {
            return Err("Mounted charges require their separate mount/lance action path".into());
        }
        if d.class_play
            .combat
            .land_movement
            .as_ref()
            .is_some_and(|context| context.load == pcgen_core::movement::LoadCategory::Overloaded)
        {
            return Err(
                "An overloaded creature's full-round five-foot movement cannot become a charge"
                    .into(),
            );
        }
        if (r.difficult_terrain || r.allies_blocking) && d.level_in_class("Swashbuckler") < 7 {
            return Err("This obstructed charge requires Swashbuckler 7 Acrobatic Charge".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.strike.target)
            .ok_or("Register the charge target")?;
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
            return Err(
                "Require a capable five-foot-space charger with positive reach and another target"
                    .into(),
            );
        }
        if crate::combat::blinded(&d.class_play, "self")
            && !self.scout_attack_blindsight(d, &r.strike.target)?
        {
            return Err(
                "This charge requires initial sight or functioning native blindsight".into(),
            );
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.strike.target)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Derived land speed unavailable")?;
        let distance = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || distance < 10
            || distance > u64::from(speed) * 2
        {
            return Err("Land charge displacement must be at least ten feet and no greater than twice current speed".into());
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
            return Err("Charge must end closer, outside the target's occupied space and within attack reach".into());
        }
        let mut working = d.clone();
        crate::reactive_actions::spend_full_round_action(&mut working.class_play)?;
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
            .ok_or("Register self")?;
        actor.x = r.x;
        actor.y = r.y;
        working.class_play.combat.tactics.native_charge_turn = Some(turn.turn);
        crate::five_foot_step::note_movement(&mut working.class_play);
        working.class_play.combat.tactics.own_move_actions = Some((turn.turn, 2));
        working.class_play.combat.tactics.pending_charge_attack =
            Some((r.strike.target.clone(), turn.turn));
        crate::feature_resolution::refresh_aura_conditions(&mut working.class_play);
        let (state, hit, mut facts) = self.weapon_hit(&working, &r.strike, 0)?;
        facts.insert(0,format!("Land charge moved {distance} feet before one melee attack: +2 attack/confirmation, -2 AC until the next actual own turn. Full-round action; no five-foot step, extra attack or opportunity immunity. Acrobatic exceptions: difficult terrain {}, blocking allies {}.",r.difficult_terrain,r.allies_blocking));
        crate::feature_resolution::finish(state, hit, facts)
    }
}
