//! Dragon #344 p.103: real attack/skill/ability penalties from precision damage.
use crate::rogue_strike::precision_pipeline::{
    ambush_hit_eligible, checked_expiry, finish_play, has_dragon344_feat, has_pack_feat,
    registered_actor, validate_ambush_queue_budget, validate_d20, validate_source_text,
    AmbushDiceCost, LegacyExt, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{ambush::AmbushPrecisionPool, class_play::ClassPlay, painful_strike::*};
pub(crate) use pcgen_engine_core::play_queries::painful_strike::{active, penalty};

fn source(value: &str) -> bool {
    validate_source_text(value, 4000, "invalid source").is_ok()
}

pub(crate) fn hand_disabled(state: &ClassPlay, target: &str, hand: &str) -> bool {
    state
        .martial_stealth
        .lacerate_outcomes
        .iter()
        .any(|effect| {
            effect.target == target
                && effect.hand == hand
                && !effect.saved
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
}

pub(crate) fn require_both_hands(state: &ClassPlay, target: &str) -> EngineResult<()> {
    if state
        .martial_stealth
        .lacerate_outcomes
        .iter()
        .any(|effect| {
            effect.target == target
                && !effect.saved
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
    {
        return Err(EngineError::rule_failure(
            "Lacerate currently prevents actions requiring both hands",
        ));
    }
    Ok(())
}

pub(crate) fn lacerate_component_hands_unavailable(state: &ClassPlay) -> EngineResult<bool> {
    if require_both_hands(state, "self").is_ok() {
        return Ok(false);
    }
    let actor = registered_actor(state, "self", "Register the actual spellcaster")?;
    let profile = state
        .martial_stealth
        .lacerate_hands
        .get("self")
        .or_missing("Record actual hand facts for casting under Lacerate")?;
    if profile.body != actor.body || profile.creature_type != actor.creature_type {
        return Err(EngineError::rule_failure(
            "Resolve changed hand anatomy before spell components",
        ));
    }
    Ok(!profile
        .hands
        .iter()
        .any(|(hand, held)| held.is_none() && !hand_disabled(state, "self", hand)))
}

pub(crate) fn require_lacerate_free_hand(state: &ClassPlay) -> EngineResult<()> {
    if lacerate_component_hands_unavailable(state)? {
        Err(EngineError::rule_failure(
            "This action requires an actual usable empty hand; an impaired or occupied hand does not qualify",
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn require_lacerate_weapon(
    state: &ClassPlay,
    weapon: &pcgen_core::EquipmentDefinition,
    two_handed: bool,
) -> EngineResult<()> {
    if !state
        .martial_stealth
        .lacerate_outcomes
        .iter()
        .any(|effect| effect.target == "self" && !effect.saved)
        && !state
            .martial_stealth
            .stunned_held_drops
            .iter()
            .any(|drop| drop.target == "self" && !drop.items.is_empty())
    {
        return Ok(());
    }
    if two_handed {
        require_both_hands(state, "self")?;
    }
    if weapon
        .type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Unarmed") || tag.eq_ignore_ascii_case("Natural"))
    {
        return Ok(());
    }
    let actor = registered_actor(state, "self", "Register the actual hand owner")?;
    let profile = state
        .martial_stealth
        .lacerate_hands
        .get("self")
        .or_missing("Record current hand ownership before using a held weapon under Lacerate")?;
    if profile.body != actor.body || profile.creature_type != actor.creature_type {
        return Err(EngineError::rule_failure(
            "Resolve changed hand anatomy before held weapon use under Lacerate",
        ));
    }
    if profile.hands.iter().any(|(hand, item)| {
        !hand_disabled(state, "self", hand)
            && item
                .as_ref()
                .is_some_and(|item| item == &weapon.id || item.eq_ignore_ascii_case(&weapon.name))
    }) {
        Ok(())
    } else {
        Err(EngineError::rule_failure(
            "The selected weapon is not recorded in a currently usable hand; dropped items require a separate pickup transition",
        ))
    }
}

fn target_profile<'a>(state: &'a ClassPlay, target: &str) -> EngineResult<&'a PainfulStrikeTarget> {
    let actor = registered_actor(state, target, "Register the actual Painful Strike target")?;
    let profile = state
        .martial_stealth
        .painful_strike_targets
        .get(target)
        .or_missing("Record whether this actual living creature can feel pain")?;
    if actor.dead || !actor.living() || !profile.can_feel_pain {
        return Err(EngineError::rule_failure(
            "Painful Strike affects only a living creature actually able to feel pain",
        ));
    }
    if profile.recorded > state.scene.encounter.seconds
        || profile.body != actor.body
        || profile.creature_type != actor.creature_type
    {
        return Err(EngineError::rule_failure(
            "Pain physiology does not describe the actor's current body/type; resolve its changed form before this ambush",
        ));
    }
    Ok(profile)
}

impl Engine {
    pub fn clear_lacerate(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.lacerate_attack = None;
        finish_play(
            state,
            true,
            vec![
                "Unused Lacerate declaration cleared; resolved hand impairment and dropped objects remain."
                    .into(),
            ],
        )
    }

    pub fn pick_up_lacerate_object(
        &self,
        d: &CharacterDraft,
        hand: &str,
        item: &str,
        evidence: &str,
        reachable: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).engine()?;
        if !reachable
            || !source(evidence)
            || hand_disabled(&d.class_play, "self", hand)
            || !(d
                .class_play
                .martial_stealth
                .lacerate_outcomes
                .iter()
                .any(|effect| effect.target == "self" && effect.dropped.as_deref() == Some(item))
                || d.class_play
                    .martial_stealth
                    .stunned_held_drops
                    .iter()
                    .any(|drop| {
                        drop.target == "self" && drop.items.values().any(|held| held == item)
                    }))
        {
            return Err(EngineError::rule_failure(
                "Pick up an actual reachable Lacerate- or stun-dropped object with a currently usable hand and source evidence",
            ));
        }
        let profile = d
            .class_play
            .martial_stealth
            .lacerate_hands
            .get("self")
            .or_missing("Register actual self hands")?;
        let actor = registered_actor(&d.class_play, "self", "Register actual self")?;
        if profile.body != actor.body || profile.creature_type != actor.creature_type {
            return Err(EngineError::rule_failure(
                "Resolve changed hand anatomy before picking up this object",
            ));
        }
        if profile.hands.get(hand) != Some(&None)
            || profile.hands.values().flatten().any(|held| held == item)
        {
            return Err(EngineError::rule_failure(
                "Choose an empty actual hand and an object not already held",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state).engine()?;
        state
            .martial_stealth
            .lacerate_hands
            .get_mut("self")
            .or_missing("Hand profile disappeared")?
            .hands
            .insert(hand.into(), Some(item.into()));
        finish_play(
            state,
            true,
            vec![format!(
                "Actual dropped object {item} picked up in hand {hand}; move action spent. Resolve pickup opportunities separately. Source: {evidence}"
            )],
        )
    }

    pub fn lacerate_available(&self, d: &CharacterDraft) -> bool {
        if !self.painful_strike_available(d) || crate::ambush::native_precision_dice(d) < 4 {
            return false;
        }
        let snapshot = self.evaluate(d);
        snapshot.is_available()
            && snapshot.stats.get("INT").copied().unwrap_or(0) >= 13
            && [
                "Combat Expertise",
                "Improved Disarm",
                "Lacerate (Dragon 344)",
            ]
            .iter()
            .all(|name| has_pack_feat(self, d, name))
    }

    pub fn queue_lacerate(
        &self,
        d: &CharacterDraft,
        attack: LacerateAttack,
        before_roll: bool,
    ) -> EngineResult<PlayResult> {
        if !before_roll
            || !self.lacerate_available(d)
            || d.class_play.martial_stealth.lacerate_attack.is_some()
            || !source(&attack.source)
            || !source(&attack.dc_source)
            || validate_d20(attack.fortitude_die, "invalid d20").is_err()
            || attack.declared != d.class_play.scene.encounter.seconds
            || attack.target == "self"
        {
            return Err(EngineError::rule_failure(
                "Acquire all Lacerate prerequisites and declare one actual hand, precision pool, Fortitude die and sourced character-level/post-mitigation damage DC interpretation before the attack",
            ));
        }
        target_profile(&d.class_play, &attack.target)?;
        let actor = registered_actor(&d.class_play, &attack.target, "Unknown Lacerate target")?;
        let hands = d
            .class_play
            .martial_stealth
            .lacerate_hands
            .get(&attack.target)
            .or_missing("Record the actual two-hand profile")?;
        if hands.body != actor.body
            || hands.creature_type != actor.creature_type
            || !hands.hands.contains_key(&attack.hand)
        {
            return Err(EngineError::rule_failure(
                "Lacerate hand identity must describe the target's actual current body",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.lacerate_attack = Some(attack);
        finish_play(
            state,
            true,
            vec![
                "Lacerate declared; the next native melee weapon attempt consumes it, including a miss or different target. No dice, action, damage or hand effect has yet been resolved."
                    .into(),
            ],
        )
    }

    pub(crate) fn pay_lacerate(
        &self,
        d: &CharacterDraft,
        attack: &LacerateAttack,
        target: &str,
        dice: &[u32],
        qualified: i64,
    ) -> EngineResult<Option<[u32; 3]>> {
        if attack.target != target || qualified <= 0 {
            return Ok(None);
        }
        if !self.lacerate_available(d) {
            return Err(EngineError::rule_failure(
                "Lacerate prerequisites are no longer active",
            ));
        }
        target_profile(&d.class_play, target)?;
        let payment = AmbushDiceCost::standard_ambush(3)?.pay_from_remaining(
            dice,
            "Lacerate needs three distinct remaining precision dice and one retained die after earlier substitutions",
        )?;
        Ok(Some([
            payment.forgone_dice[0],
            payment.forgone_dice[1],
            payment.forgone_dice[2],
        ]))
    }

    pub(crate) fn resolve_lacerate_hit(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        attack: &LacerateAttack,
        dice: [u32; 3],
        damage: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if state
            .scene
            .actors
            .get(&attack.target)
            .is_none_or(|actor| actor.dead)
        {
            facts.push(
                "Lacerate dice were spent, but the attack killed its target; no hand-use effect or extra save is created."
                    .into(),
            );
            return Ok(());
        }
        let actor = registered_actor(state, &attack.target, "Lacerate target missing")?;
        let hands = state
            .martial_stealth
            .lacerate_hands
            .get(&attack.target)
            .or_missing("Lacerate hand profile missing")?;
        if hands.body != actor.body
            || hands.creature_type != actor.creature_type
            || !hands.hands.contains_key(&attack.hand)
        {
            return Err(EngineError::rule_failure(
                "Lacerate hand physiology changed before resolution",
            ));
        }
        let dc = 10i64
            .checked_add(i64::from(d.total_level() / 2))
            .and_then(|dc| dc.checked_add(damage))
            .or_overflow("Lacerate DC overflow")?;
        let dc_i32 = i32::try_from(dc)
            .map_err(|_| EngineError::overflow("Lacerate DC exceeds supported save range"))?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            &attack.target,
            pcgen_core::magic::SaveKind::Fortitude,
            dc_i32,
            Some(attack.fortitude_die),
            facts,
        )?;
        let dropped = if saved {
            None
        } else {
            state
                .martial_stealth
                .lacerate_hands
                .get_mut(&attack.target)
                .and_then(|profile| profile.hands.get_mut(&attack.hand))
                .and_then(Option::take)
        };
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Lacerate expiry overflow",
        )?;
        state
            .martial_stealth
            .lacerate_outcomes
            .push(LacerateOutcome {
                target: attack.target.clone(),
                hand: attack.hand.clone(),
                started: state.scene.encounter.seconds,
                expires,
                damage,
                dc,
                saved,
                forgone_dice: dice,
                dropped: dropped.clone(),
                source: format!("{}; DC interpretation: {}", attack.source, attack.dc_source),
            });
        facts.push(format!(
            "Lacerate on {} hand {}: three dice paid, post-mitigation attack damage {damage}, DC {dc}, saved {saved}, dropped held identity {dropped:?}. A failed save disables this hand for one minute; no whole-body paralysis or bleeding.",
            attack.target, attack.hand
        ));
        Ok(())
    }

    pub fn record_lacerate_hands(
        &self,
        d: &CharacterDraft,
        target: &str,
        hands: std::collections::BTreeMap<String, Option<String>>,
        evidence: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        let actor = registered_actor(&d.class_play, target, "Register the actual hand owner")?;
        if !actual
            || !source(evidence)
            || hands.len() != 2
            || hands
                .keys()
                .any(|hand| hand.trim().is_empty() || hand.len() > 100)
            || hands
                .values()
                .flatten()
                .any(|item| item.trim().is_empty() || item.len() > 300)
            || d.class_play
                .martial_stealth
                .lacerate_hands
                .contains_key(target)
        {
            return Err(EngineError::invalid_input(
                "Register one new sourced actual two-hand profile; changes to held contents need their own action-aware transition",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.lacerate_hands.insert(
            target.into(),
            LacerateHands {
                body: actor.body,
                creature_type: actor.creature_type.clone(),
                hands,
                recorded: state.scene.encounter.seconds,
                source: evidence.trim().into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "{target}: actual two-hand anatomy and held-object identities recorded. This registers facts, not an attack, pickup, drop or Lacerate effect. Source: {evidence}"
            )],
        )
    }

    pub fn painful_strike_available(&self, d: &CharacterDraft) -> bool {
        if crate::ambush::native_precision_dice(d) < 3
            || !has_dragon344_feat(self, d, "painful_strike_(dragon_344)")
            || !has_pack_feat(self, d, "Power Attack")
        {
            return false;
        }
        let snapshot = self.evaluate(d);
        snapshot.is_available()
            && snapshot
                .stats
                .get("STR")
                .is_some_and(|strength| *strength >= 13)
    }

    pub fn record_painful_strike_target(
        &self,
        d: &CharacterDraft,
        target: &str,
        can_feel_pain: bool,
        source_text: &str,
        actual_physiology: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_physiology || !source(source_text) {
            return Err(EngineError::invalid_input(
                "Record sourced actual pain susceptibility, including any relevant immunity; this grants no vulnerability or attack",
            ));
        }
        let actor = registered_actor(&d.class_play, target, "Register the actual creature first")?;
        if can_feel_pain && (actor.dead || !actor.living()) {
            return Err(EngineError::rule_failure(
                "This Painful Strike profile cannot make a nonliving creature susceptible",
            ));
        }
        if active(&d.class_play, target) {
            return Err(EngineError::rule_failure(
                "An active Painful Strike retains its original physiology evidence; re-registration cannot cure or replace that effect",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.painful_strike_targets.insert(
            target.into(),
            PainfulStrikeTarget {
                body: actor.body,
                creature_type: actor.creature_type.clone(),
                can_feel_pain,
                recorded: state.scene.encounter.seconds,
                source: source_text.trim().into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Recorded actual pain susceptibility for {target}: {can_feel_pain}; current body/type retained. No vulnerability or cure granted. Source: {source_text}"
            )],
        )
    }

    pub fn queue_painful_strike_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        precision: AmbushPrecisionPool,
        source_text: &str,
        declared_before_attack_roll: bool,
    ) -> EngineResult<PlayResult> {
        if !self.painful_strike_available(d) || !declared_before_attack_roll || !source(source_text)
        {
            return Err(EngineError::rule_failure(
                "Acquire Painful Strike (Dragon 344), Strength 13, Power Attack and precision +3d6, then declare its two-die cost before the actual attack roll",
            ));
        }
        if target == "self" || d.class_play.martial_stealth.painful_strike_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Choose another creature and resolve or clear the previous Painful Strike declaration",
            ));
        }
        target_profile(&d.class_play, target)?;
        validate_ambush_queue_budget(
            self,
            d,
            target,
            precision,
            AmbushDiceCost::standard_ambush(2)?,
            "Painful Strike needs two distinct qualified dice and one retained after every declared cost in the selected pool",
        )?;
        let mut state = d.class_play.clone();
        state.martial_stealth.painful_strike_attack = Some(PainfulStrikeAttack {
            target: target.into(),
            precision,
            declared: state.scene.encounter.seconds,
            source: source_text.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Painful Strike (Dragon 344) declared against {target}, paying two {precision:?} dice on a qualified hit. One-minute -2 attack, skill and ability checks; no saving throw or separate action. Next native melee attempt consumes the declaration even on a miss or different target. Source: {source_text}"
            )],
        )
    }

    pub fn clear_painful_strike_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.painful_strike_attack = None;
        finish_play(
            state,
            true,
            vec![
                "Unused Painful Strike declaration cleared; timed effects and physiology evidence remain."
                    .into(),
            ],
        )
    }

    /// The combat caller takes the declaration before the attack and supplies
    /// only this pool's remaining dice after all previous actual payments.
    pub(crate) fn resolve_painful_strike(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &PainfulStrikeAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !ambush_hit_eligible(&declaration.target, state, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        if !self.painful_strike_available(d) || declaration.declared > state.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure(
                "Painful Strike needs the acquired original feat, current prerequisites and an actual preceding declaration",
            ));
        }
        let profile = target_profile(state, target)?.clone();
        let payment = AmbushDiceCost::standard_ambush(2)?.pay_from_remaining(
            ctx.remaining_dice,
            "Painful Strike must pay two distinct remaining d6 while retaining one in that same precision pool",
        )?;
        let dice = [payment.forgone_dice[0], payment.forgone_dice[1]];
        let forgone = payment.forgone_damage;
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Painful Strike duration overflow",
        )?;
        state
            .martial_stealth
            .painful_strike_effects
            .push(PainfulStrikeEffect {
                target: target.into(),
                precision: declaration.precision,
                forgone_dice: dice,
                started: state.scene.encounter.seconds,
                expires,
                pain_source: profile,
                source: declaration.source.clone(),
            });
        facts.push(format!(
            "Dragon 344 Painful Strike pays two {:?} dice ({forgone} damage); {target} suffers -2 attack rolls, skill checks and ability checks until second {expires}. Independent applications do not multiply this penalty or shorten previous durations. No penalty to saves, damage or AC, no save or invented positive post-DR HP-loss gate. No cure is printed; ordinary healing does not end it. Source: {}.",
            declaration.precision, declaration.source
        ));
        Ok(forgone)
    }
}
