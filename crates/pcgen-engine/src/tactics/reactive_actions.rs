//! SRD immediate/swift actions: off-turn use blocks through the next own turn.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::ClassPlay;
pub(crate) fn spend_swift(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    crate::monk_actions::require_teleport_action_available(state, enc_ledger)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err(EngineError::rule_failure(
            "A dazed actor cannot spend an action",
        ));
    }
    if crate::combat::condition(state, "self", "nauseated") {
        return Err(EngineError::rule_failure(
            "Nauseated actors may only take one move action, not a swift or immediate action",
        ));
    }
    let ledger = state
        .combat
        .tactics
        .reactive_actions
        .as_mut()
        .ok_or_else(|| EngineError::missing_evidence("Initialize actual turn tracking"))?;
    if !ledger.own_turn_open || ledger.swift_used || ledger.blocked_through_turn.is_some() {
        return Err(EngineError::rule_failure(
            "No swift action: own turn required, one swift per turn and no immediate-action debt",
        ));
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
pub(crate) fn spend_immediate(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    crate::monk_actions::require_teleport_action_available(state, enc_ledger)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err(EngineError::rule_failure(
            "A dazed actor cannot spend an action",
        ));
    }
    if crate::combat::condition(state, "self", "nauseated") {
        return Err(EngineError::rule_failure(
            "Nauseated actors may only take one move action, not a swift or immediate action",
        ));
    }
    if crate::combat::condition(state, "self", "flat-footed") {
        return Err(EngineError::rule_failure(
            "Immediate actions cannot be used while flat-footed, even with Combat Reflexes",
        ));
    }
    let ledger = state
        .combat
        .tactics
        .reactive_actions
        .as_mut()
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Initialize actual own-turn tracking before using immediate actions",
            )
        })?;
    if ledger.blocked_through_turn.is_some() {
        return Err(EngineError::rule_failure("An off-turn immediate action blocks swift/immediate actions until after the next own turn"));
    }
    if ledger.own_turn_open {
        if ledger.swift_used {
            return Err(EngineError::rule_failure(
                "An own-turn immediate action spends this turn's swift action",
            ));
        }
        ledger.swift_used = true;
    } else {
        ledger.blocked_through_turn = Some(
            ledger
                .turn
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Turn counter overflow"))?,
        );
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
pub(crate) fn spend_standard_action(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    spend_standard_action_with_music(state, enc_ledger, false)
}
/// Only the actual detection-maintenance operation preserves its own session.
/// Another detection or standard action cannot maintain this concentration.
pub(crate) fn spend_detection_standard_action(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    magic: bool,
) -> EngineResult<()> {
    if magic {
        let session = state.combat.tactics.spellthief_detect_magic.take();
        let result = spend_standard_action(state, enc_ledger);
        state.combat.tactics.spellthief_detect_magic = session;
        result
    } else {
        let session = state.combat.tactics.paladin_evil_detection.take();
        let result = spend_standard_action(state, enc_ledger);
        state.combat.tactics.paladin_evil_detection = session;
        result
    }
}
/// Used only by native music maintenance and Suggestion's explicit exception.
pub(crate) fn spend_music_standard_action(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    spend_standard_action_with_music(state, enc_ledger, true)
}
fn spend_standard_action_with_music(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    preserve_music: bool,
) -> EngineResult<()> {
    crate::monk_actions::require_teleport_action_available(state, enc_ledger)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err(EngineError::rule_failure(
            "A dazed actor cannot spend an action",
        ));
    }
    if ["nauseated", "dazed"]
        .iter()
        .any(|name| crate::combat::condition(state, "self", name))
    {
        return Err(EngineError::rule_failure(
            "A nauseated or dazed actor cannot take a standard action",
        ));
    }
    let staggered = crate::combat::condition(state, "self", "staggered");
    let Some(ledger) = state.combat.tactics.reactive_actions.as_ref() else {
        if staggered {
            return Err(EngineError::missing_evidence(
                "Track actual turns to enforce staggered action limits",
            ));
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
        return Err(EngineError::rule_failure(
            "An ordinary standard action requires the actual own turn to be open",
        ));
    }
    let turn = ledger.turn;
    if staggered
        && state
            .combat
            .tactics
            .own_move_actions
            .is_some_and(|(id, count)| id == turn && count > 0)
    {
        return Err(EngineError::rule_failure(
            "Staggered actors may take one standard or move action, not both",
        ));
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
        return Err(EngineError::rule_failure(
            "The current own turn's standard action is already consumed",
        ));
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
pub(crate) fn spend_full_round_action(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    if crate::combat::condition(state, "self", "staggered") {
        return Err(EngineError::rule_failure(
            "A staggered actor cannot take a full-round action",
        ));
    }
    let Some(ledger) = state.combat.tactics.reactive_actions.as_ref() else {
        return spend_standard_action(state, enc_ledger);
    };
    let turn = ledger.turn;
    if state
        .combat
        .tactics
        .own_move_actions
        .is_some_and(|(id, count)| id == turn && count > 0)
    {
        return Err(EngineError::rule_failure(
            "A recorded move action prevents an ordinary full-round action on this own turn",
        ));
    }
    spend_standard_action(state, enc_ledger)?;
    state.combat.tactics.own_move_actions = Some((turn, 1));
    Ok(())
}
pub(crate) fn spend_move_action(
    state: &mut ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    crate::monk_actions::require_teleport_action_available(state, enc_ledger)?;
    if crate::combat::condition(state, "self", "dazed") {
        return Err(EngineError::rule_failure(
            "A dazed actor cannot spend an action",
        ));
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
            Err(EngineError::missing_evidence(
                "Nauseated or staggered movement requires tracking the actual open own turn",
            ))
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
        return Err(EngineError::rule_failure(
            "Staggered actors may take one move or standard action, not both",
        ));
    }
    if used >= 2 {
        return Err(EngineError::rule_failure(
            "Two recorded move actions already consumed this turn's move and standard actions",
        ));
    }
    if state
        .combat
        .tactics
        .running_defense
        .is_some_and(|(turn, _)| turn == ledger.turn)
    {
        return Err(EngineError::rule_failure("A full-round run already consumed this turn's movement; no further move action or five-foot step"));
    }
    if crate::native_charge::active(state) {
        return Err(EngineError::rule_failure(
            "This turn's full-round charge already consumed movement",
        ));
    }
    if state.combat.tactics.lowered_spell_resistance_turn == Some(ledger.turn) && used >= 1 {
        return Err(EngineError::rule_failure("Lowering spell resistance spent this turn's standard action; only one move action remains"));
    }
    if state.combat.tactics.own_standard_action_turn == Some(ledger.turn) && used >= 1 {
        return Err(EngineError::rule_failure(
            "A recorded standard action leaves only one move action on this own turn",
        ));
    }
    if nauseated && used >= 1 {
        return Err(EngineError::rule_failure(
            "Nauseated actors may take only one move action on their own turn",
        ));
    }
    state.combat.tactics.own_move_actions = Some((
        ledger.turn,
        used.checked_add(1)
            .ok_or_else(|| EngineError::overflow("Move action count overflow"))?,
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
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if !actual_move_action
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "fascinated", "dazed"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Record an actual move action by a capable actor",
            ));
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Open the actual own turn before recording its movement action",
            ));
        }
        let mut state = d.class_play.clone();
        spend_move_action(&mut state, &d.encounter_ledger)?;
        crate::feature_resolution::finish(state,true,vec!["One externally resolved move action recorded for the actual own turn; nausea permits no second move action. This entry does not move positions or spend another native movement's action again.".into()])
    }
    pub fn initialize_reactive_actions(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        if d.class_play.combat.tactics.reactive_actions.is_some() {
            return Err(EngineError::rule_failure(
                "Reactive-action tracking already exists; do not reset spent actions or debt",
            ));
        }
        if d.encounter_ledger.lurk_power_drain().is_some()
            || !d.class_play.psionics.lurk_drained_points.is_empty()
        {
            return Err(EngineError::rule_failure("Restore the original turn ledger for pending Power Drain or recorded drained points"));
        }
        if d.encounter_ledger.power_attack_round().is_some()
            || d.encounter_ledger.native_attack_roll_turn().is_some()
            || !d.class_play.martial_stealth.throws_rounds.is_empty()
            || !d.class_play.combat.five_foot_steps.is_empty()
            || d.encounter_ledger.ordinary_movement_turn().is_some()
            || d.encounter_ledger.samurai_kiai_turn().is_some()
            || d.encounter_ledger.hexblade_curse_turn().is_some()
            || d.encounter_ledger.stunning_fist_used_turn().is_some()
            || !d.class_play.martial_stealth.stunning_fist_stuns.is_empty()
            || !d
                .class_play
                .martial_stealth
                .devoted_inquisitor_dazes
                .is_empty()
            || d.encounter_ledger.mounted_combat_used_turn().is_some()
            || d.class_play.combat.tactics.shield_ally_full_turn.is_some()
            || d.class_play.combat.tactics.shield_ally.is_some()
        {
            return Err(EngineError::rule_failure("Restore the original native turn ledger before reinitializing over recorded combat or movement intervals"));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.reactive_actions = Some(Default::default());
        crate::feature_resolution::finish(state,true,vec!["Swift/immediate tracking initialized outside an own turn. Record actual own-turn boundaries; elapsed seconds do not refresh these resources.".into()])
    }
    pub fn begin_reactive_turn(&self, d: &CharacterDraft, id: &str) -> EngineResult<PlayResult> {
        self.begin_reactive_turn_with_sr_choice(d, id, false, false)
    }
    pub fn begin_reactive_turn_with_sr_choice(
        &self,
        d: &CharacterDraft,
        id: &str,
        keep_sr_lowered: bool,
        standard_available: bool,
    ) -> EngineResult<PlayResult> {
        if keep_sr_lowered && crate::mantle_confusion::confused(d, "self") {
            return Err(EngineError::not_implemented("Keeping SR lowered while confused needs integrated start-of-turn behavior ordering; this one-step operation cannot adjudicate it"));
        }
        if keep_sr_lowered && !crate::spell_resistance::lowered(d, "self", false)? {
            return Err(EngineError::rule_failure("Keeping SR lowered requires it to have remained down from the preceding actual turn"));
        }
        let mut state = d.class_play.clone();
        let ledger = state
            .combat
            .tactics
            .reactive_actions
            .as_mut()
            .ok_or_else(|| {
                EngineError::missing_evidence("Initialize reactive-action tracking first")
            })?;
        if id.trim().is_empty()
            || id.len() > 200
            || ledger.turn_ids.contains(id)
            || ledger.own_turn_open
        {
            return Err(EngineError::invalid_input(
                "Supply a new actual own-turn identity after ending the previous turn",
            ));
        }
        ledger.turn = ledger
            .turn
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Turn counter overflow"))?;
        ledger.own_turn_open = true;
        ledger.swift_used = false;
        ledger.turn_ids.insert(id.into());
        let mut facts = vec![format!(
            "Own turn {id} begins. Prior off-turn immediate debt remains until this turn ends."
        )];
        let mut enc_ledger = d.encounter_ledger.clone();
        if let Some(choice) = enc_ledger.take_power_attack_round() {
            facts.push(format!("Prior Power Attack choice -{} expired at this own-turn boundary and was retained in history.", choice.penalty));
            state.combat.power_attack_history.push(choice);
        }
        crate::dark_companion::begin_owner_turn(&mut state, &mut facts);
        enc_ledger.set_native_attack_roll_turn(None);
        crate::monk_actions::expire_stunning_fist_stuns(&mut state, &mut facts);
        crate::class_actions::expire_devoted_dazes(&mut state, &mut facts);
        if enc_ledger.stunning_fist_used_turn().is_some()
            && !crate::monk_actions::stunning_fist_declaration_active(&state, &enc_ledger)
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
            context.encounter_ledger = enc_ledger.clone();
            state = self.lower_own_spell_resistance_state(&context, standard_available)?;
            facts.push("Spell resistance intentionally remains lowered across this turn boundary; this turn's standard action is spent, no opportunity is provoked and no restored-SR check is queued.".into());
        }
        self.queue_restored_self_sr(d, &mut state, &mut facts)?;
        crate::feature_resolution::finish_ledger(state, enc_ledger, true, facts)
    }
    pub fn end_reactive_turn(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let ledger = state
            .combat
            .tactics
            .reactive_actions
            .as_mut()
            .ok_or_else(|| {
                EngineError::missing_evidence("Initialize reactive-action tracking first")
            })?;
        if !ledger.own_turn_open {
            return Err(EngineError::rule_failure("No tracked own turn is open"));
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
        let mut enc_ledger = d.encounter_ledger.clone();
        for target in expired {
            enc_ledger.remove_encounter_feint(&target);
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
        crate::feature_resolution::finish_ledger(state, enc_ledger, true, facts)
    }
}
