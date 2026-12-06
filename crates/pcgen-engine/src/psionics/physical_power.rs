//! Complete Psionic p.71: Physical Power mantle's one-round granted ability.
use crate::divine_mind::aura_engine::{
    reject_rule, AuraContext, MantleAuraEngine, MantleGate, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    magic::{MantlePhysicalAbility, PhysicalPowerBoost},
};
use pcgen_engine_core::play_queries::physical_power::current;

const PHYSICAL_POWER_INCAPACITATED: &[&str] =
    &["paralyzed", "stunned", "nauseated", "panicked", "cowering"];

/// Settle actual Constitution HP at the same boundary as the score benefit.
/// A removed increase is not damage and cannot trigger damage reactions.
pub(crate) fn expire(state: &mut ClassPlay, facts: &mut Vec<String>) -> EngineResult<()> {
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
            let scene = &mut *state.scene;
            let hp = scene.health.get_mut("self").or_missing(
                "Physical Power Constitution expiry requires the original self HP record",
            )?;
            hp.maximum = hp
                .maximum
                .checked_sub(amount)
                .or_overflow("Constitution HP overflow")?;
            hp.current = hp
                .current
                .checked_sub(amount)
                .or_overflow("Constitution HP overflow")?;
            let actor = scene.actors.get_mut("self").or_missing(
                "Physical Power Constitution expiry requires the original self actor",
            )?;
            actor.dead |= hp.current <= -10 && !loyal;
            if hp.current < 0 && !loyal || actor.dead {
                actor.unconscious = true;
                hp.stable = false;
            }
            facts.push(format!("Physical Power Constitution expired: removed {amount} actual current/maximum HP; now {}/{}. This is loss of a Constitution increase, not damage or temporary HP.", hp.current, hp.maximum));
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
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_action_available()?;
        gate.require_attention()?;
        gate.require_supernatural_self()?;
        let req_msg = "Physical Power requires the acquired mantle, actual native focus and the sourced free-action circumstances";
        let trimmed_source = MantleGate::require_source(source, actual_action, 4000, req_msg)?;
        gate.require_acquired("Physical Power", req_msg)?;
        gate.require_focused(req_msg)?;
        let turn = gate.require_own_turn("Use Physical Power during an actual tracked own turn")?;
        let actor = ctx.actor("self", "Register self before activating Physical Power")?;
        reject_rule(
            actor.dead
                || actor.unconscious
                || AuraContext::has_any_condition(
                    &d.class_play,
                    "self",
                    PHYSICAL_POWER_INCAPACITATED,
                ),
            "Physical Power requires a capable actor who can take the free action",
        )?;
        reject_rule(
            ability == MantlePhysicalAbility::Constitution
                && (actor.body != TargetBody::Living || d.class_play.divine.necromancy.lich),
            "The Constitution option requires native living Constitution and HP; it cannot give a nonability a score",
        )?;
        reject_rule(
            ability == MantlePhysicalAbility::Strength
                && crate::spirit_form::incorporeal(&d.class_play, "self"),
            "Physical Power cannot supply an incorporeal creature's absent Strength score",
        )?;
        let expires = AuraContext::checked_expiry(
            d.class_play.scene.encounter.seconds,
            6,
            "Physical Power duration overflow",
        )?;
        let expires_before_turn = turn
            .checked_add(1)
            .or_overflow("Physical Power turn overflow")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        expire(&mut state, &mut facts)?;
        let before = MantleAuraEngine::draft_with_state(d, &state);
        let previous = self.evaluate(&before);
        reject_rule(
            !previous.is_available()
                || previous
                    .stats
                    .get(ability.key())
                    .is_none_or(|score| *score <= 0),
            "Resolve the native character's ability data before applying Physical Power; the option cannot create a missing ability",
        )?;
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
                .or_overflow("Constitution HP overflow")?;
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
                source: trimmed_source.into(),
            });
        if ability == MantlePhysicalAbility::Constitution {
            let after = MantleAuraEngine::draft_with_state(d, &state);
            let boosted = MantleGate::evaluate_available(
                self,
                &after,
                Some("Native Constitution-dependent values are unavailable"),
            )?;
            let added = i64::from(boosted.hit_points) - i64::from(previous.hit_points);
            reject_rule(
                added < 0,
                "Physical Power unexpectedly reduced derived HP; resolve the conflicting Constitution data before committing",
            )?;
            let hp = state
                .scene
                .health
                .get_mut("self")
                .or_missing("Initialize actual self HP before choosing Constitution")?;
            hp.maximum = hp
                .maximum
                .checked_add(added)
                .or_overflow("Constitution HP overflow")?;
            hp.current = hp
                .current
                .checked_add(added)
                .or_overflow("Constitution HP overflow")?;
            state
                .psionics
                .physical_power_boosts
                .last_mut()
                .or_rule("Physical Power activation disappeared")?
                .hp_bonus = inherited_hp
                .checked_add(added)
                .or_overflow("Constitution HP overflow")?;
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
        facts.push(format!("Physical Power: focus expended as a free action for {} +2, untyped, until second {expires} or before the next tracked own turn. Standard, move and swift actions are not consumed. Source: {source}", ability.key()));
        MantleAuraEngine::finish(state, true, facts)
    }
}
