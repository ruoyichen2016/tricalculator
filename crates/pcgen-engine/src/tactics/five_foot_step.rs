//! SRD Actions in Combat: one actual unhampered five-foot land step.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::movement::{FiveFootStep, FiveFootStepRequest};
pub(crate) fn require_no_step(state: &pcgen_core::class_play::ClassPlay) -> EngineResult<()> {
    if state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .is_some_and(|ledger| {
            state
                .combat
                .five_foot_steps
                .iter()
                .any(|step| step.turn == ledger.turn)
        })
    {
        return Err(EngineError::rule_failure(
            "An actual five-foot step already used this turn prohibits other ordinary movement",
        ));
    }
    Ok(())
}
pub(crate) fn note_movement(
    state: &pcgen_core::class_play::ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
) {
    if let Some(turn_ledger) = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn_ledger| turn_ledger.own_turn_open)
    {
        ledger.set_ordinary_movement_turn(Some(turn_ledger.turn));
    }
}
impl Engine {
    pub fn five_foot_step(
        &self,
        d: &CharacterDraft,
        request: &FiveFootStepRequest,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_nonattack_action(d)?;
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("A five-foot step requires the actual open own turn")
            })?;
        require_no_step(&d.class_play)?;
        let actor =
            d.class_play.scene.actors.get("self").ok_or_else(|| {
                EngineError::missing_evidence("Register the actual moving character")
            })?;
        if actor.dead
            || actor.unconscious
            || d.class_play.combat.tactics.riding_mount.is_some()
            || crate::bard::fascinated(d, "self")
            || crate::combat::blinded(&d.class_play, "self")
            || ["prone", "paralyzed", "bound", "immobilized", "panicked"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
            || !request.no_other_movement
            || !request.unhampered_land
            || !request.destination_clear
            || request.event.trim().is_empty()
            || request.event.len() > 200
            || request.source.trim().is_empty()
            || request.source.len() > 4000
            || request.x.unsigned_abs() > 10000
            || request.y.unsigned_abs() > 10000
            || crate::monk_actions::step_distance(actor.x, actor.y, request.x, request.y) != 5
            || d.class_play
                .combat
                .five_foot_steps
                .iter()
                .any(|step| step.request.event == request.event)
            || crate::native_charge::active(&d.class_play)
            || d.encounter_ledger.ordinary_movement_turn() == Some(ledger.turn)
            || d.class_play
                .combat
                .spider_climb_traversals
                .iter()
                .any(|movement| movement.own_turn == ledger.turn)
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(turn, _)| turn == ledger.turn)
            || d.class_play
                .martial_stealth
                .woodland_stride_moves
                .values()
                .any(|movement| movement.own_turn == ledger.turn)
        {
            return Err(EngineError::rule_failure("Require one adjacent unhampered clear land step by a capable unmounted character, no other movement this turn and unique actual source evidence"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() || snapshot.movement.get("walk").copied().unwrap_or(0) <= 5 {
            return Err(EngineError::rule_failure("An actual land speed above five feet is required; slow full-round movement is not a five-foot step"));
        }
        let mut state = d.class_play.clone();
        let mut destination = actor.clone();
        destination.x = request.x;
        destination.y = request.y;
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        state.scene.actors.insert("self".into(), destination);
        state.combat.five_foot_steps.push(FiveFootStep {
            request: request.clone(),
            turn: ledger.turn,
            seconds: state.scene.encounter.seconds,
            from: [actor.x, actor.y],
        });
        crate::feature_resolution::finish(state,true,vec![format!("Five-foot step {}: ({},{}) to ({},{}), actual own turn {}. No move/standard action or ordinary movement opportunity attack; no ten-foot Scout movement grant. Source: {}",request.event,actor.x,actor.y,request.x,request.y,ledger.turn,request.source)])
    }
}
