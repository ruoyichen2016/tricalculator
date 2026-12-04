//! Dragon #344 p.103: real attack/skill/ability penalties from precision damage.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{ambush::AmbushPrecisionPool, class_play::ClassPlay, painful_strike::*};

fn source(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4000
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
pub(crate) fn require_both_hands(state: &ClassPlay, target: &str) -> Result<(), String> {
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
        return Err("Lacerate currently prevents actions requiring both hands".into());
    }
    Ok(())
}
pub(crate) fn lacerate_component_hands_unavailable(state: &ClassPlay) -> Result<bool, String> {
    if require_both_hands(state, "self").is_ok() {
        return Ok(false);
    }
    let actor = state
        .scene
        .actors
        .get("self")
        .ok_or("Register the actual spellcaster")?;
    let profile = state
        .martial_stealth
        .lacerate_hands
        .get("self")
        .ok_or("Record actual hand facts for casting under Lacerate")?;
    if profile.body != actor.body || profile.creature_type != actor.creature_type {
        return Err("Resolve changed hand anatomy before spell components".into());
    }
    Ok(!profile
        .hands
        .iter()
        .any(|(hand, held)| held.is_none() && !hand_disabled(state, "self", hand)))
}
pub(crate) fn require_lacerate_free_hand(state: &ClassPlay) -> Result<(), String> {
    if lacerate_component_hands_unavailable(state)? {
        Err("This action requires an actual usable empty hand; an impaired or occupied hand does not qualify".into())
    } else {
        Ok(())
    }
}
pub(crate) fn require_lacerate_weapon(
    state: &ClassPlay,
    weapon: &pcgen_core::EquipmentDefinition,
    two_handed: bool,
) -> Result<(), String> {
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
    let actor = state
        .scene
        .actors
        .get("self")
        .ok_or("Register the actual hand owner")?;
    let profile = state
        .martial_stealth
        .lacerate_hands
        .get("self")
        .ok_or("Record current hand ownership before using a held weapon under Lacerate")?;
    if profile.body != actor.body || profile.creature_type != actor.creature_type {
        return Err("Resolve changed hand anatomy before held weapon use under Lacerate".into());
    }
    if profile.hands.iter().any(|(hand, item)| {
        !hand_disabled(state, "self", hand)
            && item
                .as_ref()
                .is_some_and(|item| item == &weapon.id || item.eq_ignore_ascii_case(&weapon.name))
    }) {
        Ok(())
    } else {
        Err("The selected weapon is not recorded in a currently usable hand; dropped items require a separate pickup transition".into())
    }
}
pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    state
        .martial_stealth
        .painful_strike_effects
        .iter()
        .any(|effect| {
            effect.target == target
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
}
/// This is not sickened: it has no save, damage or other sickened penalty.
/// Multiple applications supply one -2 penalty with independent expirations.
pub(crate) fn penalty(state: &ClassPlay, target: &str) -> i32 {
    if active(state, target) {
        2
    } else {
        0
    }
}

fn target_profile<'a>(
    state: &'a ClassPlay,
    target: &str,
) -> Result<&'a PainfulStrikeTarget, String> {
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or("Register the actual Painful Strike target")?;
    let profile = state
        .martial_stealth
        .painful_strike_targets
        .get(target)
        .ok_or("Record whether this actual living creature can feel pain")?;
    if actor.dead || !actor.living() || !profile.can_feel_pain {
        return Err(
            "Painful Strike affects only a living creature actually able to feel pain".into(),
        );
    }
    if profile.recorded > state.scene.encounter.seconds
        || profile.body != actor.body
        || profile.creature_type != actor.creature_type
    {
        return Err("Pain physiology does not describe the actor's current body/type; resolve its changed form before this ambush".into());
    }
    Ok(profile)
}

impl Engine {
    pub fn clear_lacerate(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.lacerate_attack = None;
        crate::feature_resolution::finish(state,true,vec!["Unused Lacerate declaration cleared; resolved hand impairment and dropped objects remain.".into()])
    }
    pub fn pick_up_lacerate_object(
        &self,
        d: &CharacterDraft,
        hand: &str,
        item: &str,
        evidence: &str,
        reachable: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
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
            return Err("Pick up an actual reachable Lacerate- or stun-dropped object with a currently usable hand and source evidence".into());
        }
        let profile = d
            .class_play
            .martial_stealth
            .lacerate_hands
            .get("self")
            .ok_or("Register actual self hands")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register actual self")?;
        if profile.body != actor.body || profile.creature_type != actor.creature_type {
            return Err("Resolve changed hand anatomy before picking up this object".into());
        }
        if profile.hands.get(hand) != Some(&None)
            || profile.hands.values().flatten().any(|held| held == item)
        {
            return Err("Choose an empty actual hand and an object not already held".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
        state
            .martial_stealth
            .lacerate_hands
            .get_mut("self")
            .ok_or("Hand profile disappeared")?
            .hands
            .insert(hand.into(), Some(item.into()));
        crate::feature_resolution::finish(state,true,vec![format!("Actual dropped object {item} picked up in hand {hand}; move action spent. Resolve pickup opportunities separately. Source: {evidence}")])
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
            .all(|name| {
                self.pack().entities.iter().any(|entity| {
                    entity.category == pcgen_core::EntityCategory::Feat
                        && entity.name.eq_ignore_ascii_case(name)
                        && crate::effects::ability_matches_draft(self.pack(), d, entity)
                })
            })
    }
    pub fn queue_lacerate(
        &self,
        d: &CharacterDraft,
        attack: LacerateAttack,
        before_roll: bool,
    ) -> Result<PlayResult, String> {
        if !before_roll
            || !self.lacerate_available(d)
            || d.class_play.martial_stealth.lacerate_attack.is_some()
            || !source(&attack.source)
            || !source(&attack.dc_source)
            || !(1..=20).contains(&attack.fortitude_die)
            || attack.declared != d.class_play.scene.encounter.seconds
            || attack.target == "self"
        {
            return Err("Acquire all Lacerate prerequisites and declare one actual hand, precision pool, Fortitude die and sourced character-level/post-mitigation damage DC interpretation before the attack".into());
        }
        target_profile(&d.class_play, &attack.target)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&attack.target)
            .ok_or("Unknown Lacerate target")?;
        let hands = d
            .class_play
            .martial_stealth
            .lacerate_hands
            .get(&attack.target)
            .ok_or("Record the actual two-hand profile")?;
        if hands.body != actor.body
            || hands.creature_type != actor.creature_type
            || !hands.hands.contains_key(&attack.hand)
        {
            return Err(
                "Lacerate hand identity must describe the target's actual current body".into(),
            );
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.lacerate_attack = Some(attack);
        crate::feature_resolution::finish(state,true,vec!["Lacerate declared; the next native melee weapon attempt consumes it, including a miss or different target. No dice, action, damage or hand effect has yet been resolved.".into()])
    }
    pub(crate) fn pay_lacerate(
        &self,
        d: &CharacterDraft,
        attack: &LacerateAttack,
        target: &str,
        dice: &[u32],
        qualified: i64,
    ) -> Result<Option<[u32; 3]>, String> {
        if attack.target != target || qualified <= 0 {
            return Ok(None);
        }
        if !self.lacerate_available(d) {
            return Err("Lacerate prerequisites are no longer active".into());
        }
        target_profile(&d.class_play, target)?;
        if dice.len() < 4 {
            return Err("Lacerate needs three distinct remaining precision dice and one retained die after earlier substitutions".into());
        }
        Ok(Some([dice[0], dice[1], dice[2]]))
    }
    pub(crate) fn resolve_lacerate_hit(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        attack: &LacerateAttack,
        dice: [u32; 3],
        damage: i64,
        facts: &mut Vec<String>,
    ) -> Result<(), String> {
        if state
            .scene
            .actors
            .get(&attack.target)
            .is_none_or(|actor| actor.dead)
        {
            facts.push("Lacerate dice were spent, but the attack killed its target; no hand-use effect or extra save is created.".into());
            return Ok(());
        }
        let actor = state
            .scene
            .actors
            .get(&attack.target)
            .ok_or("Lacerate target missing")?;
        let hands = state
            .martial_stealth
            .lacerate_hands
            .get(&attack.target)
            .ok_or("Lacerate hand profile missing")?;
        if hands.body != actor.body
            || hands.creature_type != actor.creature_type
            || !hands.hands.contains_key(&attack.hand)
        {
            return Err("Lacerate hand physiology changed before resolution".into());
        }
        let dc = 10i64
            .checked_add(i64::from(d.total_level() / 2))
            .and_then(|dc| dc.checked_add(damage))
            .ok_or("Lacerate DC overflow")?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let saved = self.effective_save(
            &context,
            &attack.target,
            pcgen_core::magic::SaveKind::Fortitude,
            i32::try_from(dc).map_err(|_| "Lacerate DC exceeds supported save range")?,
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
        state
            .martial_stealth
            .lacerate_outcomes
            .push(LacerateOutcome {
                target: attack.target.clone(),
                hand: attack.hand.clone(),
                started: state.scene.encounter.seconds,
                expires: state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(60)
                    .ok_or("Lacerate expiry overflow")?,
                damage,
                dc,
                saved,
                forgone_dice: dice,
                dropped: dropped.clone(),
                source: format!("{}; DC interpretation: {}", attack.source, attack.dc_source),
            });
        facts.push(format!("Lacerate on {} hand {}: three dice paid, post-mitigation attack damage {damage}, DC {dc}, saved {saved}, dropped held identity {dropped:?}. A failed save disables this hand for one minute; no whole-body paralysis or bleeding.",attack.target,attack.hand));
        Ok(())
    }
    pub fn record_lacerate_hands(
        &self,
        d: &CharacterDraft,
        target: &str,
        hands: std::collections::BTreeMap<String, Option<String>>,
        evidence: &str,
        actual: bool,
    ) -> Result<PlayResult, String> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the actual hand owner")?;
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
            return Err("Register one new sourced actual two-hand profile; changes to held contents need their own action-aware transition".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("{target}: actual two-hand anatomy and held-object identities recorded. This registers facts, not an attack, pickup, drop or Lacerate effect. Source: {evidence}")])
    }
    pub fn painful_strike_available(&self, d: &CharacterDraft) -> bool {
        if crate::ambush::native_precision_dice(d) < 3 {
            return false;
        }
        let selected = |key: &str| {
            self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.id.source == "dragon344_spellthief"
                    && entity.id.key == key
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
        };
        if !selected("painful_strike_(dragon_344)")
            || !self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Power Attack")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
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
    ) -> Result<PlayResult, String> {
        if !actual_physiology || !source(source_text) {
            return Err("Record sourced actual pain susceptibility, including any relevant immunity; this grants no vulnerability or attack".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the actual creature first")?;
        if can_feel_pain && (actor.dead || !actor.living()) {
            return Err(
                "This Painful Strike profile cannot make a nonliving creature susceptible".into(),
            );
        }
        if active(&d.class_play, target) {
            return Err("An active Painful Strike retains its original physiology evidence; re-registration cannot cure or replace that effect".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Recorded actual pain susceptibility for {target}: {can_feel_pain}; current body/type retained. No vulnerability or cure granted. Source: {source_text}")])
    }
    pub fn queue_painful_strike_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        precision: AmbushPrecisionPool,
        source_text: &str,
        declared_before_attack_roll: bool,
    ) -> Result<PlayResult, String> {
        if !self.painful_strike_available(d) || !declared_before_attack_roll || !source(source_text)
        {
            return Err("Acquire Painful Strike (Dragon 344), Strength 13, Power Attack and precision +3d6, then declare its two-die cost before the actual attack roll".into());
        }
        if target == "self" || d.class_play.martial_stealth.painful_strike_attack.is_some() {
            return Err("Choose another creature and resolve or clear the previous Painful Strike declaration".into());
        }
        target_profile(&d.class_play, target)?;
        let (count, damage) = match precision {
            AmbushPrecisionPool::SneakAttack => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .rogue_sneak_attack
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Sneak Attack for this target first")?;
                (
                    attack.dice.len(),
                    crate::rogue_strike::sneak_damage(d, attack)?,
                )
            }
            AmbushPrecisionPool::SuddenStrike => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .sudden_strike
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Sudden Strike for this target first")?;
                (
                    attack.dice.len(),
                    crate::ninja::sudden_strike_damage(d, attack)?,
                )
            }
            AmbushPrecisionPool::Skirmish => {
                let attack = d
                    .class_play
                    .combat
                    .tactics
                    .skirmish_strike
                    .as_ref()
                    .filter(|attack| attack.target == target)
                    .ok_or("Queue qualified native Skirmish for this target first")?;
                let snapshot = self.evaluate(d);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                (
                    attack.dice.len(),
                    crate::scout::skirmish_damage(d, &snapshot.equipment, attack)?,
                )
            }
        };
        if damage <= 0
            || count
                < 3 + crate::sensory_ambush::pending_precision_cost(
                    &d.class_play,
                    target,
                    precision,
                )
        {
            return Err("Painful Strike needs two distinct qualified dice and one retained after every declared cost in the selected pool".into());
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.painful_strike_attack = Some(PainfulStrikeAttack {
            target: target.into(),
            precision,
            declared: state.scene.encounter.seconds,
            source: source_text.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Painful Strike (Dragon 344) declared against {target}, paying two {precision:?} dice on a qualified hit. One-minute -2 attack, skill and ability checks; no saving throw or separate action. Next native melee attempt consumes the declaration even on a miss or different target. Source: {source_text}")])
    }
    pub fn clear_painful_strike_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.painful_strike_attack = None;
        crate::feature_resolution::finish(state,true,vec!["Unused Painful Strike declaration cleared; timed effects and physiology evidence remain.".into()])
    }
    /// The combat caller takes the declaration before the attack and supplies
    /// only this pool's remaining dice after all previous actual payments.
    pub(crate) fn resolve_painful_strike(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &PainfulStrikeAttack,
        target: &str,
        remaining_dice: &[u32],
        qualified_damage: i64,
        facts: &mut Vec<String>,
    ) -> Result<i64, String> {
        if declaration.target != target
            || qualified_damage <= 0
            || crate::combat::precision_damage_immune(state, target)
        {
            return Ok(0);
        }
        if !self.painful_strike_available(d) || declaration.declared > state.scene.encounter.seconds
        {
            return Err("Painful Strike needs the acquired original feat, current prerequisites and an actual preceding declaration".into());
        }
        let profile = target_profile(state, target)?.clone();
        if remaining_dice.len() < 3 || remaining_dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Painful Strike must pay two distinct remaining d6 while retaining one in that same precision pool".into());
        }
        let dice = [remaining_dice[0], remaining_dice[1]];
        let forgone = i64::from(dice[0]) + i64::from(dice[1]);
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or("Painful Strike duration overflow")?;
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
        facts.push(format!("Dragon 344 Painful Strike pays two {:?} dice ({forgone} damage); {target} suffers -2 attack rolls, skill checks and ability checks until second {expires}. Independent applications do not multiply this penalty or shorten previous durations. No penalty to saves, damage or AC, no save or invented positive post-DR HP-loss gate. No cure is printed; ordinary healing does not end it. Source: {}.",declaration.precision,declaration.source));
        Ok(forgone)
    }
}
