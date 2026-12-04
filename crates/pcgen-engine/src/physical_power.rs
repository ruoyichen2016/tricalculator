//! Complete Psionic p.71: Physical Power mantle's one-round granted ability.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    magic::{MantlePhysicalAbility, PhysicalPowerBoost},
};

fn current(state: &ClassPlay, effect: &PhysicalPowerBoost) -> bool {
    effect.ended.is_none()
        && effect.started <= state.scene.encounter.seconds
        && effect.expires > state.scene.encounter.seconds
        && state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.turn < effect.expires_before_turn)
}

/// Repeated uses of the same granted ability never add twice to one score.
/// Spending focus is the activation cost, not a maintenance condition.
pub(crate) fn ability_bonus(state: &ClassPlay, target: &str, key: &str) -> i32 {
    if target == "self"
        && state
            .psionics
            .physical_power_boosts
            .iter()
            .any(|effect| effect.ability.key() == key && current(state, effect))
    {
        2
    } else {
        0
    }
}

/// Settle actual Constitution HP at the same boundary as the score benefit.
/// A removed increase is not damage and cannot trigger damage reactions.
pub(crate) fn expire(state: &mut ClassPlay, facts: &mut Vec<String>) -> Result<(), String> {
    let due = state
        .psionics
        .physical_power_boosts
        .iter()
        .enumerate()
        .filter(|(_, effect)| effect.ended.is_none() && !current(state, effect))
        .map(|(index, effect)| (index, effect.ability, effect.hp_bonus))
        .collect::<Vec<_>>();
    for (index, ability, amount) in due {
        if amount > 0 {
            let loyal = crate::loyal_death::active(state, "self");
            let hp =
                state.scene.health.get_mut("self").ok_or(
                    "Physical Power Constitution expiry requires the original self HP record",
                )?;
            hp.maximum = hp
                .maximum
                .checked_sub(amount)
                .ok_or("Constitution HP overflow")?;
            hp.current = hp
                .current
                .checked_sub(amount)
                .ok_or("Constitution HP overflow")?;
            let actor = state
                .scene
                .actors
                .get_mut("self")
                .ok_or("Physical Power Constitution expiry requires the original self actor")?;
            actor.dead |= hp.current <= -10 && !loyal;
            if hp.current < 0 && !loyal || actor.dead {
                actor.unconscious = true;
                hp.stable = false;
            }
            facts.push(format!("Physical Power Constitution expired: removed {amount} actual current/maximum HP; now {}/{}. This is loss of a Constitution increase, not damage or temporary HP.",hp.current,hp.maximum));
            if loyal {
                facts.push("Paid Loyal Beyond Death period retains HP-threshold survival while the actual Constitution HP increase is removed. This loss creates no new injury trigger, challenge payment or extra survival round.".into());
            }
        }
        state.psionics.physical_power_boosts[index].ended = Some(state.scene.encounter.seconds);
        facts.push(format!(
            "Physical Power {} +2 ended; its spent psionic focus is not restored.",
            ability.key()
        ));
    }
    Ok(())
}

impl Engine {
    pub fn activate_physical_power_mantle(
        &self,
        d: &CharacterDraft,
        ability: MantlePhysicalAbility,
        source: &str,
        actual_action: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if !actual_action
            || source.trim().is_empty()
            || source.len() > 4000
            || !crate::mantle_access::acquired(d, "Physical Power")
            || !crate::psionic_focus::focused(&d.class_play)
        {
            return Err("Physical Power requires the acquired mantle, actual native focus and the sourced free-action circumstances".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Use Physical Power during an actual tracked own turn")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self before activating Physical Power")?;
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "stunned", "nauseated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(
                "Physical Power requires a capable actor who can take the free action".into(),
            );
        }
        if ability == MantlePhysicalAbility::Constitution
            && (actor.body != TargetBody::Living || d.class_play.divine.necromancy.lich)
        {
            return Err("The Constitution option requires native living Constitution and HP; it cannot give a nonability a score".into());
        }
        if ability == MantlePhysicalAbility::Strength
            && crate::spirit_form::incorporeal(&d.class_play, "self")
        {
            return Err(
                "Physical Power cannot supply an incorporeal creature's absent Strength score"
                    .into(),
            );
        }
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or("Physical Power duration overflow")?;
        let expires_before_turn = turn
            .turn
            .checked_add(1)
            .ok_or("Physical Power turn overflow")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        expire(&mut state, &mut facts)?;
        let mut before = d.clone();
        before.class_play = state.clone();
        let previous = self.evaluate(&before);
        if !previous.is_available()
            || previous
                .stats
                .get(ability.key())
                .is_none_or(|score| *score <= 0)
        {
            return Err("Resolve the native character's ability data before applying Physical Power; the option cannot create a missing ability".into());
        }
        // A fresh use replaces the existing same-score use, retaining any
        // already-applied Constitution HP instead of paying it twice.
        let mut inherited_hp = 0i64;
        for effect in state
            .psionics
            .physical_power_boosts
            .iter_mut()
            .filter(|effect| effect.ability == ability && effect.ended.is_none())
        {
            inherited_hp = inherited_hp
                .checked_add(effect.hp_bonus)
                .ok_or("Constitution HP overflow")?;
            effect.ended = Some(state.scene.encounter.seconds);
        }
        state.psionics.psionic_focus = None;
        state
            .psionics
            .physical_power_boosts
            .push(PhysicalPowerBoost {
                ability,
                started: state.scene.encounter.seconds,
                expires,
                expires_before_turn,
                hp_bonus: inherited_hp,
                ended: None,
                source: source.trim().into(),
            });
        if ability == MantlePhysicalAbility::Constitution {
            let mut after = d.clone();
            after.class_play = state.clone();
            let boosted = self.evaluate(&after);
            if !boosted.is_available() {
                return Err("Native Constitution-dependent values are unavailable".into());
            }
            let added = i64::from(boosted.hit_points) - i64::from(previous.hit_points);
            if added < 0 {
                return Err("Physical Power unexpectedly reduced derived HP; resolve the conflicting Constitution data before committing".into());
            }
            let hp = state
                .scene
                .health
                .get_mut("self")
                .ok_or("Initialize actual self HP before choosing Constitution")?;
            hp.maximum = hp
                .maximum
                .checked_add(added)
                .ok_or("Constitution HP overflow")?;
            hp.current = hp
                .current
                .checked_add(added)
                .ok_or("Constitution HP overflow")?;
            state
                .psionics
                .physical_power_boosts
                .last_mut()
                .ok_or("Physical Power activation disappeared")?
                .hp_bonus = inherited_hp
                .checked_add(added)
                .ok_or("Constitution HP overflow")?;
            facts.push(format!("Constitution adds {added} actual current/maximum HP, using the native per-level HP minimum; existing damage and temporary HP remain recorded."));
        }
        crate::divine_mind::interrupt_aura_meditation(
            &mut state,
            "Physical Power activation interrupted meditation",
        );
        crate::spirit_shaman::interrupt_meditation(
            &mut state,
            "A free action interrupted quiet meditation",
        );
        crate::spirit_shaman::interrupt_blessing_rite(
            &mut state,
            "A free action interrupted the meditative blessing rite",
        );
        crate::dragon_vitality::end_commune(
            &mut state,
            "Physical Power activation interrupted the commune",
        );
        facts.push(format!("Physical Power: focus expended as a free action for {} +2, untyped, until second {expires} or before the next tracked own turn. Standard, move and swift actions are not consumed. Source: {source}",ability.key()));
        crate::feature_resolution::finish(state, true, facts)
    }
}
