//! SRD immediate/swift actions: off-turn use blocks through the next own turn.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::ClassPlay;
pub(crate) fn spend_swift(state: &mut ClassPlay) -> Result<(), String> {
    crate::monk_actions::require_teleport_action_available(state)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err("A dazed actor cannot spend an action".into());
    }
    if crate::combat::condition(state, "self", "nauseated") {
        return Err(
            "Nauseated actors may only take one move action, not a swift or immediate action"
                .into(),
        );
    }
    let ledger = state
        .combat
        .tactics
        .reactive_actions
        .as_mut()
        .ok_or("Initialize actual turn tracking")?;
    if !ledger.own_turn_open || ledger.swift_used || ledger.blocked_through_turn.is_some() {
        return Err(
            "No swift action: own turn required, one swift per turn and no immediate-action debt"
                .into(),
        );
    }
    ledger.swift_used = true;
    crate::dragon_vitality::end_commune(state, "Another swift action interrupted the commune");
    crate::spirit_shaman::interrupt_meditation(
        state,
        "A swift action interrupted quiet meditation",
    );
    crate::spirit_shaman::interrupt_blessing_rite(
        state,
        "A swift action interrupted the meditative blessing rite",
    );
    Ok(())
}
pub(crate) fn spend_immediate(state: &mut ClassPlay) -> Result<(), String> {
    crate::monk_actions::require_teleport_action_available(state)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err("A dazed actor cannot spend an action".into());
    }
    if crate::combat::condition(state, "self", "nauseated") {
        return Err(
            "Nauseated actors may only take one move action, not a swift or immediate action"
                .into(),
        );
    }
    if crate::combat::condition(state, "self", "flat-footed") {
        return Err(
            "Immediate actions cannot be used while flat-footed, even with Combat Reflexes".into(),
        );
    }
    let ledger = state
        .combat
        .tactics
        .reactive_actions
        .as_mut()
        .ok_or("Initialize actual own-turn tracking before using immediate actions")?;
    if ledger.blocked_through_turn.is_some() {
        return Err("An off-turn immediate action blocks swift/immediate actions until after the next own turn".into());
    }
    if ledger.own_turn_open {
        if ledger.swift_used {
            return Err("An own-turn immediate action spends this turn's swift action".into());
        }
        ledger.swift_used = true;
    } else {
        ledger.blocked_through_turn =
            Some(ledger.turn.checked_add(1).ok_or("Turn counter overflow")?);
    }
    crate::dragon_vitality::end_commune(state, "Another immediate action interrupted the commune");
    crate::spirit_shaman::interrupt_meditation(
        state,
        "An immediate action interrupted quiet meditation",
    );
    crate::spirit_shaman::interrupt_blessing_rite(
        state,
        "An immediate action interrupted the meditative blessing rite",
    );
    Ok(())
}
/// Record a standard action on the actual turn. Legacy untracked encounters
/// still rely on the caller's explicit available-action fact.
pub(crate) fn spend_standard_action(state: &mut ClassPlay) -> Result<(), String> {
    spend_standard_action_with_music(state, false)
}
/// Only the actual detection-maintenance operation preserves its own session.
/// Another detection or standard action cannot maintain this concentration.
pub(crate) fn spend_detection_standard_action(
    state: &mut ClassPlay,
    magic: bool,
) -> Result<(), String> {
    if magic {
        let session = state.combat.tactics.spellthief_detect_magic.take();
        let result = spend_standard_action(state);
        state.combat.tactics.spellthief_detect_magic = session;
        result
    } else {
        let session = state.combat.tactics.paladin_evil_detection.take();
        let result = spend_standard_action(state);
        state.combat.tactics.paladin_evil_detection = session;
        result
    }
}
/// Used only by native music maintenance and Suggestion's explicit exception.
pub(crate) fn spend_music_standard_action(state: &mut ClassPlay) -> Result<(), String> {
    spend_standard_action_with_music(state, true)
}
fn spend_standard_action_with_music(
    state: &mut ClassPlay,
    preserve_music: bool,
) -> Result<(), String> {
    crate::monk_actions::require_teleport_action_available(state)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err("A dazed actor cannot spend an action".into());
    }
    if ["nauseated", "dazed"]
        .iter()
        .any(|name| crate::combat::condition(state, "self", name))
    {
        return Err("A nauseated or dazed actor cannot take a standard action".into());
    }
    let staggered = crate::combat::condition(state, "self", "staggered");
    let Some(ledger) = state.combat.tactics.reactive_actions.as_ref() else {
        if staggered {
            return Err("Track actual turns to enforce staggered action limits".into());
        }
        if !preserve_music {
            crate::bard::end_concentrating_music(state);
        }
        crate::dragon_vitality::end_commune(
            state,
            "Another standard action interrupted the commune",
        );
        crate::spirit_shaman::interrupt_meditation(
            state,
            "A standard action interrupted quiet meditation",
        );
        crate::spirit_shaman::interrupt_blessing_rite(
            state,
            "A standard action interrupted the meditative blessing rite",
        );
        crate::augment_familiar::end_self_concentration(state);
        crate::concentration::end_detection_concentration(state);
        return Ok(());
    };
    if !ledger.own_turn_open {
        return Err("An ordinary standard action requires the actual own turn to be open".into());
    }
    let turn = ledger.turn;
    if staggered
        && state
            .combat
            .tactics
            .own_move_actions
            .is_some_and(|(id, count)| id == turn && count > 0)
    {
        return Err("Staggered actors may take one standard or move action, not both".into());
    }
    if state.combat.tactics.own_standard_action_turn == Some(turn)
        || state.combat.tactics.lowered_spell_resistance_turn == Some(turn)
        || crate::native_charge::active(state)
        || state
            .combat
            .tactics
            .running_defense
            .is_some_and(|(id, _)| id == turn)
        || state
            .combat
            .tactics
            .own_move_actions
            .is_some_and(|(id, count)| id == turn && count >= 2)
    {
        return Err("The current own turn's standard action is already consumed".into());
    }
    state.combat.tactics.own_standard_action_turn = Some(turn);
    crate::concentration::end_detection_concentration(state);
    crate::augment_familiar::end_self_concentration(state);
    if !preserve_music {
        crate::bard::end_concentrating_music(state);
    }
    crate::dragon_vitality::end_commune(state, "Another standard action interrupted the commune");
    crate::spirit_shaman::interrupt_meditation(
        state,
        "A standard action interrupted quiet meditation",
    );
    crate::spirit_shaman::interrupt_blessing_rite(
        state,
        "A standard action interrupted the meditative blessing rite",
    );
    Ok(())
}
/// Spend the standard and move portions together. This does not prohibit a
/// legal five-foot step or consume a separate swift/immediate action.
pub(crate) fn spend_full_round_action(state: &mut ClassPlay) -> Result<(), String> {
    if crate::combat::condition(state, "self", "staggered") {
        return Err("A staggered actor cannot take a full-round action".into());
    }
    let Some(ledger) = state.combat.tactics.reactive_actions.as_ref() else {
        return spend_standard_action(state);
    };
    let turn = ledger.turn;
    if state
        .combat
        .tactics
        .own_move_actions
        .is_some_and(|(id, count)| id == turn && count > 0)
    {
        return Err(
            "A recorded move action prevents an ordinary full-round action on this own turn".into(),
        );
    }
    spend_standard_action(state)?;
    state.combat.tactics.own_move_actions = Some((turn, 1));
    Ok(())
}
pub(crate) fn spend_move_action(state: &mut ClassPlay) -> Result<(), String> {
    crate::monk_actions::require_teleport_action_available(state)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err("A dazed actor cannot spend an action".into());
    }
    let nauseated = crate::combat::condition(state, "self", "nauseated");
    let staggered = crate::combat::condition(state, "self", "staggered");
    let Some(ledger) = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|ledger| ledger.own_turn_open)
    else {
        return if nauseated || staggered {
            Err("Nauseated or staggered movement requires tracking the actual open own turn".into())
        } else {
            crate::dragon_vitality::end_commune(
                state,
                "Another move action interrupted the commune",
            );
            crate::spirit_shaman::interrupt_meditation(
                state,
                "A move action interrupted quiet meditation",
            );
            crate::spirit_shaman::interrupt_blessing_rite(
                state,
                "A move action interrupted the meditative blessing rite",
            );
            Ok(())
        };
    };
    let used = state
        .combat
        .tactics
        .own_move_actions
        .filter(|(turn, _)| *turn == ledger.turn)
        .map(|(_, used)| used)
        .unwrap_or(0);
    if staggered
        && (used > 0
            || state.combat.tactics.own_standard_action_turn == Some(ledger.turn)
            || state.combat.tactics.lowered_spell_resistance_turn == Some(ledger.turn))
    {
        return Err("Staggered actors may take one move or standard action, not both".into());
    }
    if used >= 2 {
        return Err(
            "Two recorded move actions already consumed this turn's move and standard actions"
                .into(),
        );
    }
    if state
        .combat
        .tactics
        .running_defense
        .is_some_and(|(turn, _)| turn == ledger.turn)
    {
        return Err("A full-round run already consumed this turn's movement; no further move action or five-foot step".into());
    }
    if crate::native_charge::active(state) {
        return Err("This turn's full-round charge already consumed movement".into());
    }
    if state.combat.tactics.lowered_spell_resistance_turn == Some(ledger.turn) && used >= 1 {
        return Err("Lowering spell resistance spent this turn's standard action; only one move action remains".into());
    }
    if state.combat.tactics.own_standard_action_turn == Some(ledger.turn) && used >= 1 {
        return Err(
            "A recorded standard action leaves only one move action on this own turn".into(),
        );
    }
    if nauseated && used >= 1 {
        return Err("Nauseated actors may take only one move action on their own turn".into());
    }
    state.combat.tactics.own_move_actions = Some((
        ledger.turn,
        used.checked_add(1).ok_or("Move action count overflow")?,
    ));
    crate::dragon_vitality::end_commune(state, "Another move action interrupted the commune");
    crate::spirit_shaman::interrupt_meditation(state, "A move action interrupted quiet meditation");
    crate::spirit_shaman::interrupt_blessing_rite(
        state,
        "A move action interrupted the meditative blessing rite",
    );
    Ok(())
}
impl Engine {
    pub fn record_spent_move_action(
        &self,
        d: &CharacterDraft,
        actual_move_action: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if !actual_move_action
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "fascinated", "dazed"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("Record an actual move action by a capable actor".into());
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Open the actual own turn before recording its movement action".into());
        }
        let mut state = d.class_play.clone();
        spend_move_action(&mut state)?;
        crate::feature_resolution::finish(state,true,vec!["One externally resolved move action recorded for the actual own turn; nausea permits no second move action. This entry does not move positions or spend another native movement's action again.".into()]).map_err(Into::into)
    }
    pub fn initialize_reactive_actions(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        if d.class_play.combat.tactics.reactive_actions.is_some() {
            return Err(
                "Reactive-action tracking already exists; do not reset spent actions or debt"
                    .into(),
            );
        }
        if d.class_play.psionics.lurk_power_drain.is_some()
            || !d.class_play.psionics.lurk_drained_points.is_empty()
        {
            return Err("Restore the original turn ledger for pending Power Drain or recorded drained points".into());
        }
        if d.class_play.combat.power_attack_round.is_some()
            || d.class_play.combat.native_attack_roll_turn.is_some()
            || !d.class_play.martial_stealth.throws_rounds.is_empty()
            || !d.class_play.combat.five_foot_steps.is_empty()
            || d.class_play.combat.ordinary_movement_turn.is_some()
            || d.class_play.combat.samurai_kiai_turn.is_some()
            || d.class_play.arcane.hexblade_curse_turn.is_some()
            || d.class_play
                .martial_stealth
                .stunning_fist_used_turn
                .is_some()
            || !d.class_play.martial_stealth.stunning_fist_stuns.is_empty()
            || !d
                .class_play
                .martial_stealth
                .devoted_inquisitor_dazes
                .is_empty()
            || d.class_play.combat.mounted_combat_used_turn.is_some()
            || d.class_play.combat.tactics.shield_ally_full_turn.is_some()
            || d.class_play.combat.tactics.shield_ally.is_some()
        {
            return Err("Restore the original native turn ledger before reinitializing over recorded combat or movement intervals".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.reactive_actions = Some(Default::default());
        crate::feature_resolution::finish(state,true,vec!["Swift/immediate tracking initialized outside an own turn. Record actual own-turn boundaries; elapsed seconds do not refresh these resources.".into()]).map_err(Into::into)
    }
    pub fn begin_reactive_turn(&self, d: &CharacterDraft, id: &str) -> Result<PlayResult, String> {
        self.begin_reactive_turn_with_sr_choice(d, id, false, false)
    }
    pub fn begin_reactive_turn_with_sr_choice(
        &self,
        d: &CharacterDraft,
        id: &str,
        keep_sr_lowered: bool,
        standard_available: bool,
    ) -> Result<PlayResult, String> {
        if keep_sr_lowered && crate::mantle_confusion::confused(d, "self") {
            return Err("Keeping SR lowered while confused needs integrated start-of-turn behavior ordering; this one-step operation cannot adjudicate it".into());
        }
        if keep_sr_lowered && !crate::spell_resistance::lowered(d, "self", false)? {
            return Err("Keeping SR lowered requires it to have remained down from the preceding actual turn".into());
        }
        let mut state = d.class_play.clone();
        let ledger = state
            .combat
            .tactics
            .reactive_actions
            .as_mut()
            .ok_or("Initialize reactive-action tracking first")?;
        if id.trim().is_empty()
            || id.len() > 200
            || ledger.turn_ids.contains(id)
            || ledger.own_turn_open
        {
            return Err(
                "Supply a new actual own-turn identity after ending the previous turn".into(),
            );
        }
        ledger.turn = ledger.turn.checked_add(1).ok_or("Turn counter overflow")?;
        ledger.own_turn_open = true;
        ledger.swift_used = false;
        ledger.turn_ids.insert(id.into());
        let mut facts = vec![format!(
            "Own turn {id} begins. Prior off-turn immediate debt remains until this turn ends."
        )];
        if let Some(choice) = state.combat.power_attack_round.take() {
            facts.push(format!("Prior Power Attack choice -{} expired at this own-turn boundary and was retained in history.",choice.penalty));
            state.combat.power_attack_history.push(choice);
        }
        crate::dark_companion::begin_owner_turn(&mut state, &mut facts);
        state.combat.native_attack_roll_turn = None;
        crate::monk_actions::expire_stunning_fist_stuns(&mut state, &mut facts);
        crate::class_actions::expire_devoted_dazes(&mut state, &mut facts);
        if state.martial_stealth.stunning_fist_used_turn.is_some()
            && !crate::monk_actions::stunning_fist_declaration_active(&state)
            && state.combat.tactics.stunning_fist.take().is_some()
        {
            facts.push("Unused prior-turn Stunning Fist declaration expired; its daily use remains spent. The new actual turn supplies the next round's allowance.".into());
        }
        if state.combat.tactics.shield_ally.take().is_some() {
            facts.push("Shield Ally ended at the start of this actual own turn; previously committed hit absorption choices remain attached to their hits.".into());
        }
        if keep_sr_lowered {
            let mut context = d.clone();
            context.class_play = state;
            state = self.lower_own_spell_resistance_state(&context, standard_available)?;
            facts.push("Spell resistance intentionally remains lowered across this turn boundary; this turn's standard action is spent, no opportunity is provoked and no restored-SR check is queued.".into());
        }
        self.queue_restored_self_sr(d, &mut state, &mut facts)?;
        crate::feature_resolution::finish(state, true, facts).map_err(Into::into)
    }
    pub fn end_reactive_turn(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        let ledger = state
            .combat
            .tactics
            .reactive_actions
            .as_mut()
            .ok_or("Initialize reactive-action tracking first")?;
        if !ledger.own_turn_open {
            return Err("No tracked own turn is open".into());
        }
        ledger.own_turn_open = false;
        if ledger
            .blocked_through_turn
            .is_some_and(|turn| turn <= ledger.turn)
        {
            ledger.blocked_through_turn = None;
        }
        let ended_turn = ledger.turn;
        let expired = state
            .combat
            .feint_timing
            .iter()
            .filter(|(_, timing)| {
                timing
                    .expires_own_turn
                    .is_some_and(|expiry| expiry <= ended_turn)
            })
            .map(|(target, _)| target.clone())
            .collect::<Vec<_>>();
        for target in expired {
            state.scene.encounter.feints.remove(&target);
            state.combat.feint_timing.remove(&target);
        }
        for pool in &mut state.psionics.lurk_drained_points {
            if pool.usable_turn <= ended_turn {
                pool.remaining = 0;
            }
        }
        crate::psionic_focus::refresh(&mut state);
        let mut facts=vec!["Own turn ends; immediate-action debt due through this turn is discharged. An off-turn immediate action may now consume the following turn's swift action.".into()];
        let weapons = state
            .combat
            .tactics
            .weapon_finesse_sequences
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        for weapon in weapons {
            crate::weapon_finesse::close_sequence(&mut state, &weapon, &mut facts);
        }
        crate::feature_resolution::finish(state, true, facts).map_err(Into::into)
    }
}
