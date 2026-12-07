//! PHB II p.27: Bond of Loyalty. Native spell conditions and external abilities
//! retain distinct identities so a successful retry cannot clear unrelated effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{CastEffect, ClassPlay},
    magic::SaveKind,
    tactics::{LoyaltyEffect, RallyFearEffect},
};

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
    state: &mut ClassPlay,
    key: &str,
    target: &str,
    multiplier: u32,
) -> EngineResult<()> {
    use pcgen_core::combat::SpellCondition;
    let now = state.scene.encounter.seconds;
    let expires = now
        .checked_add(
            6u64.checked_mul(u64::from(multiplier))
                .ok_or_else(|| EngineError::overflow("Fear residual duration overflow"))?,
        )
        .ok_or_else(|| EngineError::overflow("Fear residual expiry overflow"))?;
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

fn validate_rally_encounter_sources(
    d: &CharacterDraft,
    effect: &RallyFearEffect,
) -> EngineResult<()> {
    for source in &effect.encounter_sources {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Use a bounded exact encounter fear source",
            ));
        }
        if source == "Samurai Staredown" {
            return Err(EngineError::rule_failure("Staredown is an opposed skill/level check, not a fear effect with an original saving throw for Call to Battle"));
        }
        if source.starts_with("Frightful Presence (") && effect.save != SaveKind::Will {
            return Err(EngineError::rule_failure(
                "Frightful Presence retains its original Will saving throw",
            ));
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
                return Err(EngineError::rule_failure("Rally save/DC/expiry must match the recorded original fear event; conflicting overlaps require their own resolution"));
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
            return Err(EngineError::rule_failure(
                "The selected encounter fear source does not affect this recipient",
            ));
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
            return Err(EngineError::rule_failure(
                "The rally record cannot extend beyond its bound encounter fear duration",
            ));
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
            return Err(EngineError::rule_failure(
                "This encounter fear source already has an active rally record",
            ));
        }
    }
    Ok(())
}

fn validate_rally_ability_active<'a>(
    d: &'a CharacterDraft,
    id: &str,
) -> EngineResult<&'a RallyFearEffect> {
    let effect = d
        .class_play
        .combat
        .tactics
        .rally_effects
        .get(id)
        .filter(|effect| !effect.ended && effect.expires > d.class_play.scene.encounter.seconds)
        .ok_or_else(|| EngineError::rule_failure("Select an ongoing sourced fear effect"))?;
    for source in &effect.encounter_sources {
        if let Some(original) = d
            .class_play
            .scene
            .fear_save_sources
            .get(&crate::fear::save_source_key(&effect.target, source))
            .filter(|original| original.expires > d.class_play.scene.encounter.seconds)
        {
            if original.ambiguous || effect.dc != original.dc || effect.save != SaveKind::Will {
                return Err(EngineError::rule_failure("The bound presence source changed or has ambiguous original DCs; no challenge is spent"));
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
        return Err(EngineError::rule_failure(
            "The bound encounter fear ended; do not spend a challenge on an ended source",
        ));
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
        return Err(EngineError::rule_failure("No bound fear condition remains active; do not spend a challenge retrying an ended effect"));
    }
    Ok(effect)
}

fn apply_rally_ability_success(
    state: &mut ClassPlay,
    id: &str,
    effect: &RallyFearEffect,
) -> EngineResult<()> {
    state
        .combat
        .tactics
        .rally_effects
        .get_mut(id)
        .ok_or_else(|| EngineError::missing_evidence("Fear effect unavailable"))?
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
    Ok(())
}

impl Engine {
    fn knight_challenge_budget(
        &self,
        d: &CharacterDraft,
        unavailable_message: &str,
    ) -> EngineResult<(u32, u32)> {
        let cap = self
            .class_feature_values(d)?
            .into_iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .ok_or_else(|| EngineError::rule_data(unavailable_message))?
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or_else(|| EngineError::overflow("Challenge budget overflow"))?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        Ok((cap, spent))
    }

    fn resolve_call_to_battle_spell_target<'a>(
        &self,
        d: &'a CharacterDraft,
        target: &str,
        key: &str,
    ) -> EngineResult<(&'a CastEffect, SaveKind, bool)> {
        let casting = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .ok_or_else(|| EngineError::invalid_input("Unknown fear casting"))?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&casting.spell)
                    || spell.id.eq_ignore_ascii_case(&casting.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Original spell unavailable"))?;
        if !spell
            .descriptors
            .iter()
            .any(|descriptor| descriptor.eq_ignore_ascii_case("Fear"))
        {
            return Err(EngineError::rule_failure(
                "Select a native spell with the Fear descriptor",
            ));
        }
        let defense = casting
            .defense
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Original saving throw unavailable"))?;
        let fear_partial =
            spell.name.eq_ignore_ascii_case("Fear") && defense.save == SaveKind::Will;
        if defense.save == SaveKind::None
            || !fear_partial && defense.on_save != pcgen_core::magic::SaveEffect::Negates
        {
            return Err(EngineError::needs_ruling("This path automates negating fear saves and Fear's one-round shaken result; adjudicate other partial-save text outcomes at the table"));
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
            return Err(EngineError::rule_failure(
                "Fear retry requires its ongoing panicked or shaken native condition",
            ));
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
            return Err(EngineError::rule_failure(
                "The selected casting has no ongoing native condition on the ally",
            ));
        }
        Ok((casting, defense.save, fear_partial))
    }

    fn resolve_bond_of_loyalty_source(
        &self,
        d: &CharacterDraft,
        key: &str,
        native_spell: bool,
        now: u64,
    ) -> EngineResult<(SaveKind, i32, i32, bool)> {
        if !native_spell {
            let effect = d
                .class_play
                .combat
                .tactics
                .loyalty_effects
                .get(key)
                .ok_or_else(|| {
                    EngineError::invalid_input("Unknown external mind-affecting effect")
                })?;
            if effect.ended || effect.expires <= now {
                return Err(EngineError::rule_failure("This effect has already ended"));
            }
            return Ok((effect.save, effect.dc, 0, false));
        }
        let casting = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .ok_or_else(|| EngineError::invalid_input("Unknown native casting"))?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&casting.spell)
                    || spell.id.eq_ignore_ascii_case(&casting.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Spell source unavailable"))?;
        if !spell.descriptors.iter().any(|descriptor| {
            descriptor.eq_ignore_ascii_case("Mind-Affecting")
                || descriptor.eq_ignore_ascii_case("Mind Affecting")
        }) {
            return Err(EngineError::rule_failure(
                "The native spell must have the mind-affecting descriptor",
            ));
        }
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|effect| effect.casting == key && effect.target == "self" && effect.expires > now)
        {
            return Err(EngineError::rule_failure(
                "No ongoing native spell condition from this casting affects self",
            ));
        }
        let defense = casting.defense.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("Original spell saving throw unavailable")
        })?;
        let fear_partial =
            spell.name.eq_ignore_ascii_case("Fear") && defense.save == SaveKind::Will;
        if defense.on_save != pcgen_core::magic::SaveEffect::Negates && !fear_partial {
            return Err(EngineError::needs_ruling("This native retry automates negating saves and Fear; adjudicate other partial-save text outcomes at the table"));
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
            return Err(EngineError::rule_failure(
                "Fear retry requires a current native panic or shaken condition",
            ));
        }
        let save = defense.save;
        if save == SaveKind::None {
            return Err(EngineError::rule_failure(
                "The effect has no original saving throw to retry",
            ));
        }
        let extra = self.class_spell_save_bonus(d, "self", &casting.spell, save)?
            + self.resist_natures_lure_bonus(d, "self", &casting.origin, save)?
            + self.courage_spell_save_bonus(d, "self", &casting.spell, save)?;
        Ok((save, casting.save_dc, extra, fear_partial))
    }

    pub fn record_rally_from_presence(
        &self,
        d: &CharacterDraft,
        id: &str,
        source_key: &str,
    ) -> EngineResult<PlayResult> {
        let source = d
            .class_play
            .scene
            .fear_save_sources
            .get(source_key)
            .filter(|source| source.expires > d.class_play.scene.encounter.seconds)
            .ok_or_else(|| {
                EngineError::rule_failure("Select an active source-bound Frightful Presence event")
            })?;
        if source.ambiguous {
            return Err(EngineError::needs_ruling("Overlapping same-source presence events have different original DCs; resolve that source-specific overlap before a retry"));
        }
        self.record_rally_fear(
            d,
            id,
            RallyFearEffect {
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
    ) -> EngineResult<PlayResult> {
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
            return Err(EngineError::rule_failure(
                "Require Bond of Loyalty, unused Lucky, a free save queue and a replacement d20",
            ));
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
        .ok_or_else(|| EngineError::missing_evidence("Original saving throw unavailable"))?;
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: loyalty_lucky_source(d, key, native_spell),
            save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec!["Lucky replacement die queued for this Bond of Loyalty source and current turn/time only; its daily use is spent only if the original retry fails.".into()])
    }

    pub fn record_rally_fear(
        &self,
        d: &CharacterDraft,
        id: &str,
        effect: RallyFearEffect,
        negating_fear_save: bool,
    ) -> EngineResult<PlayResult> {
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
            return Err(EngineError::invalid_input("Record a unique sourced ongoing fear effect, its original negating save/DC and recipient"));
        }
        if effect
            .conditions
            .values()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1
        {
            return Err(EngineError::invalid_input(
                "A fear ability record may bind only one source casting",
            ));
        }
        if effect.encounter_sources.len() > 1
            || !effect.encounter_sources.is_empty() && !effect.conditions.is_empty()
        {
            return Err(EngineError::invalid_input("Bind one original fear source, using either spell-condition identities or an exact encounter source"));
        }
        validate_rally_encounter_sources(d, &effect)?;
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
            return Err(EngineError::rule_failure(
                "A native fear condition is already bound to an active rally record",
            ));
        }
        for (key, casting) in &effect.conditions {
            let condition = d
                .class_play
                .combat
                .combat_state
                .effects
                .get(key)
                .ok_or_else(|| EngineError::invalid_input("Unknown bound fear condition"))?;
            if condition.target != effect.target
                || condition.casting != *casting
                || condition.expires <= d.class_play.scene.encounter.seconds
                || !matches!(
                    condition.condition,
                    pcgen_core::combat::SpellCondition::Shaken
                        | pcgen_core::combat::SpellCondition::Panicked
                )
            {
                return Err(EngineError::rule_failure("Bind only current fear conditions belonging to the recorded recipient and source casting"));
            }
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.rally_effects.insert(id.into(), effect);
        crate::feature_resolution::finish(state,true,vec!["Sourced fear effect recorded for Call to Battle; no save retry or class resource has been granted by registration.".into()])
    }

    pub fn call_to_battle_ability(
        &self,
        d: &CharacterDraft,
        id: &str,
        roll: u32,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let effect = validate_rally_ability_active(d, id)?;
        if d.level_in_class("Knight") < 8 || !crate::knight_defense::lawful(d) {
            return Err(EngineError::rule_failure(
                "Require an active lawful Knight 8 and a saving-throw d20",
            ));
        }
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input(
                "Require an active lawful Knight 8 and a saving-throw d20",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(&effect.target)
            .ok_or_else(|| EngineError::missing_evidence("Register ally"))?;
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
            return Err(EngineError::rule_failure(
                "Require a capable knight and another living ally",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot.stats.get("CHA").unwrap_or(&10) - 10)
            .div_euclid(2)
            .max(0);
        let (cap, spent) = self.knight_challenge_budget(d, "Challenge budget unavailable")?;
        if spent >= cap {
            return Err(EngineError::rule_failure("No challenges remain"));
        }
        let mut context = d.clone();
        let saves = context
            .class_play
            .scene
            .defenses
            .get_mut(&effect.target)
            .ok_or_else(|| EngineError::missing_evidence("Record ally saves"))?;
        let bonus = match effect.save {
            SaveKind::Fortitude => &mut saves.fortitude,
            SaveKind::Reflex => &mut saves.reflex,
            SaveKind::Will => &mut saves.will,
            _ => return Err(EngineError::invalid_input("Unsupported original save")),
        };
        *bonus = bonus
            .checked_add(charisma)
            .ok_or_else(|| EngineError::overflow("Rally save bonus overflow"))?;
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
        crate::reactive_actions::spend_swift(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("Knight: Knight's Challenge".into(), spent + 1);
        if saved {
            apply_rally_ability_success(&mut state, id, effect)?;
        }
        facts.push(format!("Call to Battle: fear ability {id}; original {:?} DC {}, +{charisma} Knight Charisma; saved {saved}. One swift action and challenge use spent. Only bound native fear records are removed; unbound external consequences require synchronization with their source tracker.", effect.save, effect.dc));
        crate::feature_resolution::finish(state, saved, facts)
    }

    /// Native negating fear saves and the specific Fear spell's partial result.
    pub fn call_to_battle_spell(
        &self,
        d: &CharacterDraft,
        target: &str,
        key: &str,
        roll: u32,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if d.level_in_class("Knight") < 8 || !crate::knight_defense::lawful(d) {
            return Err(EngineError::rule_failure(
                "Call to Battle requires an active lawful Knight of level 8",
            ));
        }
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input(
                "Supply the ally's saving-throw d20",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let ally = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register ally"))?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || ally.dead
            || target == "self"
            || !ally.allied
        {
            return Err(EngineError::rule_failure(
                "Require a capable knight and another living allied recipient",
            ));
        }
        let (casting, save, fear_partial) =
            self.resolve_call_to_battle_spell_target(d, target, key)?;
        let (cap, spent) = self.knight_challenge_budget(d, "Challenge budget unavailable")?;
        if spent >= cap {
            return Err(EngineError::rule_failure(
                "No Knight's Challenge uses remain",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot.stats.get("CHA").unwrap_or(&10) - 10)
            .div_euclid(2)
            .max(0);
        let nature = self.resist_natures_lure_bonus(d, target, &casting.origin, save)?;
        let extra = charisma
            .checked_add(self.class_spell_save_bonus(d, target, &casting.spell, save)?)
            .and_then(|value| value.checked_add(nature))
            .ok_or_else(|| EngineError::overflow("Retry save bonus overflow"))?;
        let mut context = d.clone();
        let saves = context
            .class_play
            .scene
            .defenses
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record ally saving throws"))?;
        let bonus = match save {
            SaveKind::Fortitude => &mut saves.fortitude,
            SaveKind::Reflex => &mut saves.reflex,
            SaveKind::Will => &mut saves.will,
            _ => {
                return Err(EngineError::invalid_input(
                    "Unsupported original saving throw",
                ))
            }
        };
        *bonus = bonus
            .checked_add(extra)
            .ok_or_else(|| EngineError::overflow("Retry save bonus overflow"))?;
        let mut facts = vec![];
        let saved = self.effective_fear_save(
            &context,
            target,
            save,
            casting.save_dc,
            Some(roll),
            &mut facts,
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state, &d.encounter_ledger)?;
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
        facts.push(format!("Call to Battle: one swift action and challenge use; ally {target} retries original {save:?} DC {} with +{charisma} from the knight's Charisma. Saved {saved}; the selected source's successful-save outcome applies only to this ally.", casting.save_dc));
        crate::feature_resolution::finish(state, saved, facts)
    }

    pub fn record_loyalty_effect(
        &self,
        d: &CharacterDraft,
        id: &str,
        effect: LoyaltyEffect,
        ongoing_mind_affecting: bool,
    ) -> EngineResult<PlayResult> {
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
            return Err(EngineError::invalid_input("Record a unique ongoing mind-affecting ability, its original saving throw/DC and future expiration"));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .loyalty_effects
            .insert(id.into(), effect);
        crate::feature_resolution::finish(state,true,vec![format!("External mind-affecting effect {id} recorded for Bond of Loyalty. Its other consequences remain in the external effect tracker.")])
    }

    pub fn bond_of_loyalty(
        &self,
        d: &CharacterDraft,
        key: &str,
        native_spell: bool,
        roll: u32,
    ) -> EngineResult<PlayResult> {
        let (next_ledger, effective) =
            crate::knight_defense::ledger::prepare_bond_of_loyalty_ledger(d)?;
        let d = &effective;
        if d.level_in_class("Knight") < 16 {
            return Err(EngineError::rule_failure(
                "Bond of Loyalty requires Knight 16",
            ));
        }
        if !crate::knight_defense::lawful(d) {
            return Err(EngineError::rule_failure(
                "A nonlawful ex-knight cannot spend Knight's Challenge uses",
            ));
        }
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input(
                "Supply a saving-throw d20 from 1 to 20",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure("A conscious knight is required"));
        }
        let now = d.class_play.scene.encounter.seconds;
        let actual_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| {
                if !ledger.own_turn_open
                    || d.class_play.combat.tactics.loyalty_action_turn == Some(ledger.turn)
                {
                    Err(EngineError::rule_failure(
                        "Bond of Loyalty requires an open own turn and can be used only once that turn",
                    ))
                } else {
                    Ok(ledger.turn)
                }
            })
            .transpose()?;
        if actual_turn.is_none() && d.class_play.combat.tactics.loyalty_next_use > now {
            return Err(EngineError::rule_failure(
                "Bond of Loyalty has already been used this round",
            ));
        }
        let (save, dc, extra, fear_partial) =
            self.resolve_bond_of_loyalty_source(d, key, native_spell, now)?;
        let (cap, spent) =
            self.knight_challenge_budget(d, "Knight's Challenge daily budget unavailable")?;
        if spent >= cap {
            return Err(EngineError::rule_failure(
                "No Knight's Challenge uses remain",
            ));
        }
        let bonus = self
            .effective_save_bonus(d, "self", save)?
            .checked_add(extra)
            .ok_or_else(|| EngineError::overflow("Save bonus overflow"))?;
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
            spent
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Challenge use overflow"))?,
        );
        state.combat.tactics.loyalty_next_use = now
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        state.combat.tactics.loyalty_action_turn = actual_turn;
        if saved {
            if native_spell {
                if fear_partial {
                    let multiplier = d
                        .class_play
                        .scene
                        .cast_effects
                        .get(key)
                        .ok_or_else(|| EngineError::missing_evidence("Casting unavailable"))?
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
                    .ok_or_else(|| EngineError::missing_evidence("Effect unavailable"))?
                    .ended = true;
            }
        }
        facts.extend([
            format!("Bond of Loyalty: free-action {save:?} retry {roll} + {bonus} vs original DC {dc}; saved {saved}. One challenge use spent on either result. Control by the effect does not prevent this use; {}.", if actual_turn.is_some() { "once per tracked own turn" } else { "untracked encounter uses a six-second reuse interval" }),
            if native_spell {
                "Success applies only this casting's successful-save outcome on self; Fear leaves one-round shaken, while negating saves end the recipient effect. Other recipients remain.".into()
            } else {
                "Success ends only the selected external effect record. Update that effect's consequences in the external tracker; unrelated scene conditions are not cleared.".into()
            },
        ]);
        let play = crate::feature_resolution::finish(state, saved, facts)?;
        crate::knight_defense::ledger::finalize_tactics_pools_and_lockouts(
            self,
            d,
            next_ledger,
            play,
        )
    }
}
