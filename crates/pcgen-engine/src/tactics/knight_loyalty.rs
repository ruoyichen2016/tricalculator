//! PHB II p.27: Bond of Loyalty. Native spell conditions and external abilities
//! retain distinct identities so a successful retry cannot clear unrelated effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{magic::SaveKind, tactics::LoyaltyEffect};
fn loyalty_lucky_source(d: &CharacterDraft, key: &str, native: bool) -> String {
    format!(
        "loyalty:{native}:{}:{}:{key}",
        d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map_or(0, |turn| turn.turn),
        d.class_play.scene.encounter.seconds
    )
}
fn fear_success(
    state: &mut pcgen_core::class_play::ClassPlay,
    key: &str,
    target: &str,
    multiplier: u32,
) -> Result<(), String> {
    use pcgen_core::combat::SpellCondition;
    let now = state.scene.encounter.seconds;
    let expires = now
        .checked_add(
            6u64.checked_mul(u64::from(multiplier))
                .ok_or("Fear residual duration overflow")?,
        )
        .ok_or("Fear residual expiry overflow")?;
    for effect in state
        .combat
        .combat_state
        .effects
        .values_mut()
        .filter(|effect| effect.casting == key && effect.target == target && effect.expires > now)
    {
        match effect.condition {
            SpellCondition::Panicked => {
                effect.condition = SpellCondition::Shaken;
                effect.expires = expires;
            }
            SpellCondition::Shaken => effect.expires = effect.expires.min(expires),
            _ => {}
        }
    }
    Ok(())
}
impl Engine {
    pub fn record_rally_from_presence(
        &self,
        d: &CharacterDraft,
        id: &str,
        source_key: &str,
    ) -> Result<PlayResult, String> {
        let source = d
            .class_play
            .scene
            .fear_save_sources
            .get(source_key)
            .filter(|source| source.expires > d.class_play.scene.encounter.seconds)
            .ok_or("Select an active source-bound Frightful Presence event")?;
        if source.ambiguous {
            return Err("Overlapping same-source presence events have different original DCs; resolve that source-specific overlap before a retry".into());
        }
        self.record_rally_fear(
            d,
            id,
            pcgen_core::tactics::RallyFearEffect {
                target: source.target.clone(),
                source: format!("Original Frightful Presence event {}", source.event),
                save: SaveKind::Will,
                dc: source.dc,
                expires: source.expires,
                ended: false,
                conditions: Default::default(),
                encounter_sources: vec![source.condition_source.clone()],
            },
            true,
        )
    }
    pub fn queue_loyalty_lucky(
        &self,
        d: &CharacterDraft,
        key: &str,
        native_spell: bool,
        reroll: u32,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Knight") < 16
            || d.level_in_class("Swashbuckler") < 11
            || !(1..=20).contains(&reroll)
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
        {
            return Err(
                "Require Bond of Loyalty, unused Lucky, a free save queue and a replacement d20"
                    .into(),
            );
        }
        let save = if native_spell {
            d.class_play
                .scene
                .cast_effects
                .get(key)
                .and_then(|casting| casting.defense.as_ref())
                .map(|defense| defense.save)
        } else {
            d.class_play
                .combat
                .tactics
                .loyalty_effects
                .get(key)
                .filter(|effect| {
                    !effect.ended && effect.expires > d.class_play.scene.encounter.seconds
                })
                .map(|effect| effect.save)
        }
        .filter(|save| *save != SaveKind::None)
        .ok_or("Original saving throw unavailable")?;
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: loyalty_lucky_source(d, key, native_spell),
            save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec!["Lucky replacement die queued for this Bond of Loyalty source and current turn/time only; its daily use is spent only if the original retry fails.".into()]).map_err(Into::into)
    }
    pub fn record_rally_fear(
        &self,
        d: &CharacterDraft,
        id: &str,
        effect: pcgen_core::tactics::RallyFearEffect,
        negating_fear_save: bool,
    ) -> Result<PlayResult, String> {
        if !negating_fear_save
            || id.trim().is_empty()
            || id.len() > 200
            || effect.source.trim().is_empty()
            || effect.source.len() > 1000
            || effect.save == SaveKind::None
            || !(0..=10000).contains(&effect.dc)
            || effect.ended
            || effect.expires <= d.class_play.scene.encounter.seconds
            || effect.conditions.len() > 100
            || d.class_play.combat.tactics.rally_effects.contains_key(id)
            || !d.class_play.scene.actors.contains_key(&effect.target)
        {
            return Err("Record a unique sourced ongoing fear effect, its original negating save/DC and recipient".into());
        }
        if effect
            .conditions
            .values()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1
        {
            Err("A fear ability record may bind only one source casting")?;
        }
        if effect.encounter_sources.len() > 1
            || !effect.encounter_sources.is_empty() && !effect.conditions.is_empty()
        {
            return Err("Bind one original fear source, using either spell-condition identities or an exact encounter source".into());
        }
        for source in &effect.encounter_sources {
            if source.trim().is_empty() || source.len() > 1000 {
                return Err("Use a bounded exact encounter fear source".into());
            }
            if source == "Samurai Staredown" {
                return Err("Staredown is an opposed skill/level check, not a fear effect with an original saving throw for Call to Battle".into());
            }
            if source.starts_with("Frightful Presence (") && effect.save != SaveKind::Will {
                return Err("Frightful Presence retains its original Will saving throw".into());
            }
            if let Some(original) = d
                .class_play
                .scene
                .fear_save_sources
                .get(&crate::fear::save_source_key(&effect.target, source))
                .filter(|original| original.expires > d.class_play.scene.encounter.seconds)
            {
                if original.ambiguous
                    || effect.dc != original.dc
                    || effect.save != SaveKind::Will
                    || effect.expires > original.expires
                {
                    return Err("Rally save/DC/expiry must match the recorded original fear event; conflicting overlaps require their own resolution".into());
                }
            }
            let active = d
                .class_play
                .scene
                .encounter
                .conditions
                .iter()
                .filter(|condition| {
                    condition.target == effect.target
                        && condition.source == *source
                        && ["shaken", "frightened", "panicked"].contains(&condition.name.as_str())
                        && condition.remaining_seconds != Some(0)
                })
                .collect::<Vec<_>>();
            if active.is_empty() {
                return Err(
                    "The selected encounter fear source does not affect this recipient".into(),
                );
            }
            if !active.iter().any(|condition| {
                condition.remaining_seconds.is_none_or(|seconds| {
                    d.class_play
                        .scene
                        .encounter
                        .seconds
                        .checked_add(u64::from(seconds))
                        .is_some_and(|expiry| expiry >= effect.expires)
                })
            }) {
                return Err(
                    "The rally record cannot extend beyond its bound encounter fear duration"
                        .into(),
                );
            }
            if d.class_play
                .combat
                .tactics
                .rally_effects
                .values()
                .any(|existing| {
                    existing.target == effect.target
                        && !existing.ended
                        && existing.expires > d.class_play.scene.encounter.seconds
                        && existing.encounter_sources.contains(source)
                })
            {
                return Err("This encounter fear source already has an active rally record".into());
            }
        }
        if d.class_play
            .combat
            .tactics
            .rally_effects
            .values()
            .any(|existing| {
                !existing.ended
                    && existing.expires > d.class_play.scene.encounter.seconds
                    && effect
                        .conditions
                        .keys()
                        .any(|key| existing.conditions.contains_key(key))
            })
        {
            Err("A native fear condition is already bound to an active rally record")?;
        }
        for (key, casting) in &effect.conditions {
            let condition = d
                .class_play
                .combat
                .combat_state
                .effects
                .get(key)
                .ok_or("Unknown bound fear condition")?;
            if condition.target != effect.target
                || condition.casting != *casting
                || condition.expires <= d.class_play.scene.encounter.seconds
                || !matches!(
                    condition.condition,
                    pcgen_core::combat::SpellCondition::Shaken
                        | pcgen_core::combat::SpellCondition::Panicked
                )
            {
                return Err("Bind only current fear conditions belonging to the recorded recipient and source casting".into());
            }
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.rally_effects.insert(id.into(), effect);
        crate::feature_resolution::finish(state,true,vec!["Sourced fear effect recorded for Call to Battle; no save retry or class resource has been granted by registration.".into()]).map_err(Into::into)
    }
    pub fn call_to_battle_ability(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let effect = d
            .class_play
            .combat
            .tactics
            .rally_effects
            .get(id)
            .filter(|effect| !effect.ended && effect.expires > d.class_play.scene.encounter.seconds)
            .ok_or("Select an ongoing sourced fear effect")?;
        for source in &effect.encounter_sources {
            if let Some(original) = d
                .class_play
                .scene
                .fear_save_sources
                .get(&crate::fear::save_source_key(&effect.target, source))
                .filter(|original| original.expires > d.class_play.scene.encounter.seconds)
            {
                if original.ambiguous || effect.dc != original.dc || effect.save != SaveKind::Will {
                    return Err("The bound presence source changed or has ambiguous original DCs; no challenge is spent".into());
                }
            }
        }
        if !effect.encounter_sources.is_empty()
            && !d
                .class_play
                .scene
                .encounter
                .conditions
                .iter()
                .any(|condition| {
                    condition.target == effect.target
                        && effect.encounter_sources.contains(&condition.source)
                        && ["shaken", "frightened", "panicked"].contains(&condition.name.as_str())
                        && condition.remaining_seconds != Some(0)
                })
        {
            return Err(
                "The bound encounter fear ended; do not spend a challenge on an ended source"
                    .into(),
            );
        }
        if !effect.conditions.is_empty()
            && !effect.conditions.iter().any(|(key, casting)| {
                d.class_play
                    .combat
                    .combat_state
                    .effects
                    .get(key)
                    .is_some_and(|condition| {
                        condition.casting == *casting
                            && condition.target == effect.target
                            && condition.expires > d.class_play.scene.encounter.seconds
                            && matches!(
                                condition.condition,
                                pcgen_core::combat::SpellCondition::Shaken
                                    | pcgen_core::combat::SpellCondition::Panicked
                            )
                    })
            })
        {
            Err("No bound fear condition remains active; do not spend a challenge retrying an ended effect")?;
        }
        if d.level_in_class("Knight") < 8
            || !crate::knight_defense::lawful(d)
            || !(1..=20).contains(&roll)
        {
            return Err("Require an active lawful Knight 8 and a saving-throw d20".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(&effect.target)
            .ok_or("Register ally")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || ["dazed", "stunned", "paralyzed"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || ally.dead
            || !ally.allied
            || effect.target == "self"
        {
            Err("Require a capable knight and another living ally")?;
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = (*snapshot.stats.get("CHA").unwrap_or(&10) - 10)
            .div_euclid(2)
            .max(0);
        let cap = self
            .class_feature_values(d)?
            .iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .ok_or("Challenge budget unavailable")?
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or("Challenge budget overflow")?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err("No challenges remain".into());
        }
        let mut context = d.clone();
        let saves = context
            .class_play
            .scene
            .defenses
            .get_mut(&effect.target)
            .ok_or("Record ally saves")?;
        let bonus = match effect.save {
            SaveKind::Fortitude => &mut saves.fortitude,
            SaveKind::Reflex => &mut saves.reflex,
            SaveKind::Will => &mut saves.will,
            _ => return Err("Unsupported original save".into()),
        };
        *bonus = bonus
            .checked_add(charisma)
            .ok_or("Rally save bonus overflow")?;
        let mut facts = vec![];
        let saved = self.effective_fear_save(
            &context,
            &effect.target,
            effect.save,
            effect.dc,
            Some(roll),
            &mut facts,
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("Knight: Knight's Challenge".into(), spent + 1);
        if saved {
            state
                .combat
                .tactics
                .rally_effects
                .get_mut(id)
                .ok_or("Fear effect unavailable")?
                .ended = true;
            for (key, casting) in &effect.conditions {
                if state
                    .combat
                    .combat_state
                    .effects
                    .get(key)
                    .is_some_and(|condition| {
                        condition.target == effect.target
                            && condition.casting == *casting
                            && matches!(
                                condition.condition,
                                pcgen_core::combat::SpellCondition::Shaken
                                    | pcgen_core::combat::SpellCondition::Panicked
                            )
                    })
                {
                    state.combat.combat_state.effects.remove(key);
                }
            }
            state.scene.encounter.conditions.retain(|condition| {
                !(condition.target == effect.target
                    && effect.encounter_sources.contains(&condition.source)
                    && ["shaken", "frightened", "panicked"].contains(&condition.name.as_str()))
            });
        }
        facts.push(format!("Call to Battle: fear ability {id}; original {:?} DC {}, +{charisma} Knight Charisma; saved {saved}. One swift action and challenge use spent. Only bound native fear records are removed; unbound external consequences require synchronization with their source tracker.",effect.save,effect.dc));
        crate::feature_resolution::finish(state, saved, facts).map_err(Into::into)
    }
    /// Native negating fear saves and the specific Fear spell's partial result.
    pub fn call_to_battle_spell(
        &self,
        d: &CharacterDraft,
        target: &str,
        key: &str,
        roll: u32,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if d.level_in_class("Knight") < 8 || !crate::knight_defense::lawful(d) {
            return Err("Call to Battle requires an active lawful Knight of level 8".into());
        }
        if !(1..=20).contains(&roll) {
            return Err("Supply the ally's saving-throw d20".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register ally")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || ally.dead
            || target == "self"
            || !ally.allied
        {
            return Err("Require a capable knight and another living allied recipient".into());
        }
        let casting = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .ok_or("Unknown fear casting")?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&casting.spell)
                    || spell.id.eq_ignore_ascii_case(&casting.spell)
            })
            .ok_or("Original spell unavailable")?;
        if !spell
            .descriptors
            .iter()
            .any(|descriptor| descriptor.eq_ignore_ascii_case("Fear"))
        {
            return Err("Select a native spell with the Fear descriptor".into());
        }
        let defense = casting
            .defense
            .as_ref()
            .ok_or("Original saving throw unavailable")?;
        let fear_partial =
            spell.name.eq_ignore_ascii_case("Fear") && defense.save == SaveKind::Will;
        if defense.save == SaveKind::None
            || !fear_partial && defense.on_save != pcgen_core::magic::SaveEffect::Negates
        {
            return Err("This path supports negating fear saves and Fear's one-round shaken result; other partial outcomes need their own transition".into());
        }
        if fear_partial
            && !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == key
                        && effect.target == target
                        && effect.expires > d.class_play.scene.encounter.seconds
                        && matches!(
                            effect.condition,
                            pcgen_core::combat::SpellCondition::Panicked
                                | pcgen_core::combat::SpellCondition::Shaken
                        )
                })
        {
            return Err(
                "Fear retry requires its ongoing panicked or shaken native condition".into(),
            );
        }
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|effect| {
                effect.casting == key
                    && effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Err("The selected casting has no ongoing native condition on the ally".into());
        }
        let features = self.class_feature_values(d)?;
        let cap = features
            .iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .ok_or("Challenge budget unavailable")?
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or("Challenge budget overflow")?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err("No Knight's Challenge uses remain".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = (*snapshot.stats.get("CHA").unwrap_or(&10) - 10)
            .div_euclid(2)
            .max(0);
        let nature = self.resist_natures_lure_bonus(d, target, &casting.origin, defense.save)?;
        let extra = charisma
            .checked_add(self.class_spell_save_bonus(d, target, &casting.spell, defense.save)?)
            .and_then(|value| value.checked_add(nature))
            .ok_or("Retry save bonus overflow")?;
        let mut context = d.clone();
        let saves = context
            .class_play
            .scene
            .defenses
            .get_mut(target)
            .ok_or("Record ally saving throws")?;
        let bonus = match defense.save {
            SaveKind::Fortitude => &mut saves.fortitude,
            SaveKind::Reflex => &mut saves.reflex,
            SaveKind::Will => &mut saves.will,
            _ => return Err("Unsupported original saving throw".into()),
        };
        *bonus = bonus
            .checked_add(extra)
            .ok_or("Retry save bonus overflow")?;
        let mut facts = vec![];
        let saved = self.effective_fear_save(
            &context,
            target,
            defense.save,
            casting.save_dc,
            Some(roll),
            &mut facts,
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state)?;
        state
            .scene
            .resources
            .daily
            .insert("Knight: Knight's Challenge".into(), spent + 1);
        if saved {
            if fear_partial {
                fear_success(&mut state, key, target, casting.duration_multiplier)?;
                facts.push("Fear successful-save outcome: selected native panic becomes shaken for one round, respecting the frozen duration multiplier. Existing shaken duration is never extended; unrelated sources remain.".into());
            } else {
                crate::spellthief_effect::end_source_target_effects(&mut state, key, target);
            }
        }
        facts.push(format!("Call to Battle: one swift action and challenge use; ally {target} retries original {:?} DC {} with +{charisma} from the knight's Charisma. Saved {saved}; the selected source's successful-save outcome applies only to this ally.",defense.save,casting.save_dc));
        crate::feature_resolution::finish(state, saved, facts).map_err(Into::into)
    }
    pub fn record_loyalty_effect(
        &self,
        d: &CharacterDraft,
        id: &str,
        effect: LoyaltyEffect,
        ongoing_mind_affecting: bool,
    ) -> Result<PlayResult, String> {
        if id.trim().is_empty()
            || id.len() > 200
            || effect.source.trim().is_empty()
            || effect.source.len() > 1000
            || effect.save == SaveKind::None
            || !(0..=10000).contains(&effect.dc)
            || effect.expires <= d.class_play.scene.encounter.seconds
            || effect.ended
            || !ongoing_mind_affecting
            || d.class_play.combat.tactics.loyalty_effects.contains_key(id)
        {
            return Err("Record a unique ongoing mind-affecting ability, its original saving throw/DC and future expiration".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .loyalty_effects
            .insert(id.into(), effect);
        crate::feature_resolution::finish(state,true,vec![format!("External mind-affecting effect {id} recorded for Bond of Loyalty. Its other consequences remain in the external effect tracker.")]).map_err(Into::into)
    }

    pub fn bond_of_loyalty(
        &self,
        d: &CharacterDraft,
        key: &str,
        native_spell: bool,
        roll: u32,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Knight") < 16 {
            return Err("Bond of Loyalty requires Knight 16".into());
        }
        if !crate::knight_defense::lawful(d) {
            return Err("A nonlawful ex-knight cannot spend Knight's Challenge uses".into());
        }
        if !(1..=20).contains(&roll) {
            return Err("Supply a saving-throw d20 from 1 to 20".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious {
            return Err("A conscious knight is required".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let actual_turn=d.class_play.combat.tactics.reactive_actions.as_ref().map(|ledger| {
            if !ledger.own_turn_open || d.class_play.combat.tactics.loyalty_action_turn==Some(ledger.turn) {
                Err("Bond of Loyalty requires an open own turn and can be used only once that turn")
            } else {Ok(ledger.turn)}
        }).transpose()?;
        if actual_turn.is_none() && d.class_play.combat.tactics.loyalty_next_use > now {
            return Err("Bond of Loyalty has already been used this round".into());
        }
        let (save, dc, extra, fear_partial) = if native_spell {
            let casting = d
                .class_play
                .scene
                .cast_effects
                .get(key)
                .ok_or("Unknown native casting")?;
            let spell = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(&casting.spell)
                        || spell.id.eq_ignore_ascii_case(&casting.spell)
                })
                .ok_or("Spell source unavailable")?;
            if !spell.descriptors.iter().any(|descriptor| {
                descriptor.eq_ignore_ascii_case("Mind-Affecting")
                    || descriptor.eq_ignore_ascii_case("Mind Affecting")
            }) {
                return Err("The native spell must have the mind-affecting descriptor".into());
            }
            if !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == key && effect.target == "self" && effect.expires > now
                })
            {
                return Err(
                    "No ongoing native spell condition from this casting affects self".into(),
                );
            }
            let defense = casting
                .defense
                .as_ref()
                .ok_or("Original spell saving throw unavailable")?;
            let fear_partial =
                spell.name.eq_ignore_ascii_case("Fear") && defense.save == SaveKind::Will;
            if defense.on_save != pcgen_core::magic::SaveEffect::Negates && !fear_partial {
                return Err("This native retry supports negating saves and Fear; other partial-save outcomes need their own transition".into());
            }
            if fear_partial
                && !d
                    .class_play
                    .combat
                    .combat_state
                    .effects
                    .values()
                    .any(|effect| {
                        effect.casting == key
                            && effect.target == "self"
                            && effect.expires > now
                            && matches!(
                                effect.condition,
                                pcgen_core::combat::SpellCondition::Panicked
                                    | pcgen_core::combat::SpellCondition::Shaken
                            )
                    })
            {
                return Err(
                    "Fear retry requires a current native panic or shaken condition".into(),
                );
            }
            let save = defense.save;
            if save == SaveKind::None {
                return Err("The effect has no original saving throw to retry".into());
            }
            let extra = self.class_spell_save_bonus(d, "self", &casting.spell, save)?
                + self.resist_natures_lure_bonus(d, "self", &casting.origin, save)?
                + self.courage_spell_save_bonus(d, "self", &casting.spell, save)?;
            (save, casting.save_dc, extra, fear_partial)
        } else {
            let effect = d
                .class_play
                .combat
                .tactics
                .loyalty_effects
                .get(key)
                .ok_or("Unknown external mind-affecting effect")?;
            if effect.ended || effect.expires <= now {
                return Err("This effect has already ended".into());
            }
            (effect.save, effect.dc, 0, false)
        };
        let cap = self
            .class_feature_values(d)?
            .into_iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .ok_or("Knight's Challenge daily budget unavailable")?
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or("Challenge budget overflow")?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err("No Knight's Challenge uses remain".into());
        }
        let bonus = self
            .effective_save_bonus(d, "self", save)?
            .checked_add(extra)
            .ok_or("Save bonus overflow")?;
        let original_saved =
            crate::feature_resolution::saving_throw_succeeds(d, "self", roll, bonus, i64::from(dc));
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let roll = crate::swashbuckler::lucky_save_roll(
            d,
            &mut state,
            &loyalty_lucky_source(d, key, native_spell),
            save,
            roll,
            original_saved,
            &mut facts,
        )?;
        let saved =
            crate::feature_resolution::saving_throw_succeeds(d, "self", roll, bonus, i64::from(dc));
        crate::dragon_vitality::end_commune(
            &mut state,
            "Bond of Loyalty free action interrupted the commune",
        );
        state.scene.resources.daily.insert(
            "Knight: Knight's Challenge".into(),
            spent.checked_add(1).ok_or("Challenge use overflow")?,
        );
        state.combat.tactics.loyalty_next_use = now.checked_add(6).ok_or("Time overflow")?;
        state.combat.tactics.loyalty_action_turn = actual_turn;
        if saved {
            if native_spell {
                if fear_partial {
                    let multiplier = d
                        .class_play
                        .scene
                        .cast_effects
                        .get(key)
                        .ok_or("Casting unavailable")?
                        .duration_multiplier;
                    fear_success(&mut state, key, "self", multiplier)?;
                } else {
                    crate::spellthief_effect::end_source_target_effects(&mut state, key, "self");
                }
            } else {
                state
                    .combat
                    .tactics
                    .loyalty_effects
                    .get_mut(key)
                    .ok_or("Effect unavailable")?
                    .ended = true;
            }
        }
        facts.extend([format!("Bond of Loyalty: free-action {save:?} retry {roll} + {bonus} vs original DC {dc}; saved {saved}. One challenge use spent on either result. Control by the effect does not prevent this use; {}.",if actual_turn.is_some() {"once per tracked own turn"} else {"untracked encounter uses a six-second reuse interval"}),
            if native_spell {"Success applies only this casting's successful-save outcome on self; Fear leaves one-round shaken, while negating saves end the recipient effect. Other recipients remain.".into()}
            else {"Success ends only the selected external effect record. Update that effect's consequences in the external tracker; unrelated scene conditions are not cleared.".into()}]);
        crate::feature_resolution::finish(state, saved, facts).map_err(Into::into)
    }
}
