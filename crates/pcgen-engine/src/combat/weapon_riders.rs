//! Phase 7: Post-damage hit riders and follow-ups (Burning Link, Devoted
//! Inquisitor, Lacerate, Crippling Strike, Lurk augments, Swashbuckler
//! critical abilities, Monk declared blows & Stunning Fist, and Spellthief
//! Cursed Blow opportunities).

use super::conditions::immune;
use super::weapon_attack::{WeaponDeliveryContext, WeaponHitResolution};
use super::weapon_roll::AttackCommitOutcome;
use crate::{CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;

fn lurk_augment_dc(
    snap: &CharacterSnapshot,
    power_points: u32,
    extra: i32,
    overflow_msg: &str,
) -> EngineResult<i32> {
    let intel = snap
        .stats
        .get("INT")
        .copied()
        .ok_or_else(|| EngineError::rule_data("Lurk Intelligence unavailable"))?;
    let pp_bonus =
        i32::try_from(power_points / 2).map_err(|_| EngineError::overflow(overflow_msg))?;
    Ok(10 + (intel - 10).div_euclid(2) + pp_bonus + extra)
}

fn validate_lurk_save_evidence(
    save_target: &str,
    save_seconds: u64,
    save_die: u32,
    save_source: &str,
    expected_target: &str,
    expected_seconds: u64,
    err_msg: &str,
) -> EngineResult<()> {
    if save_target != expected_target
        || save_seconds != expected_seconds
        || !(1..=20).contains(&save_die)
        || save_source.trim().is_empty()
    {
        return Err(EngineError::invalid_input(err_msg));
    }
    Ok(())
}

impl Engine {
    fn resolve_lurk_synaptic_disconnect(
        &self,
        d: &CharacterDraft,
        snap: &CharacterSnapshot,
        target: &str,
        augment: LurkSynaptic,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<()> {
        let state = &mut commit.state;
        let facts = &mut commit.facts;
        if !state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| !actor.dead)
        {
            return Ok(());
        }
        let save = augment.save.ok_or_else(|| {
            EngineError::missing_evidence(
                "Prepare current target Will d20 for Synaptic Disconnect before this hit",
            )
        })?;
        validate_lurk_save_evidence(
            &save.target,
            save.seconds,
            save.die,
            &save.source,
            target,
            state.scene.encounter.seconds,
            "Synaptic Disconnect save evidence is stale or belongs to another target",
        )?;
        let dc = lurk_augment_dc(snap, augment.power_points, 0, "Synaptic DC overflow")?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let bonus =
            self.effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            &context,
            target,
            save.die,
            bonus,
            i64::from(dc),
        );
        facts.push(format!(
            "Synaptic Disconnect Will {} + {bonus} vs DC {dc}: saved {saved}. Source: {}",
            save.die, save.source
        ));
        if !saved {
            let ends_on_turn = state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|turn| {
                    turn.turn
                        .checked_add(1)
                        .ok_or_else(|| EngineError::overflow("Synaptic turn overflow"))
                })
                .transpose()?;
            commit.ledger.push_synaptic_block(SynapticBlock {
                target: target.to_string(),
                expires: state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Synaptic expiry overflow"))?,
                ends_on_turn,
                source: augment.source,
            });
        }
        Ok(())
    }

    fn resolve_lurk_stunning_attack(
        &self,
        d: &CharacterDraft,
        snap: &CharacterSnapshot,
        target: &str,
        augment: LurkStunning,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if !state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| !actor.dead)
        {
            return Ok(());
        }
        if immune(state, target, BodyImmunity::Stunning) {
            facts.push(
                "Stunning Attack: target is immune to stunning; activation remains spent.".into(),
            );
            return Ok(());
        }
        let save = augment.save.ok_or_else(|| {
            EngineError::missing_evidence(
                "Prepare current target Fortitude d20 for Stunning Attack before this hit",
            )
        })?;
        validate_lurk_save_evidence(
            &save.target,
            save.seconds,
            save.die,
            &save.source,
            target,
            state.scene.encounter.seconds,
            "Stunning Attack save evidence is stale or belongs to another target",
        )?;
        let dire_stun = self.lurk_dire_stun(d);
        let rounds = if dire_stun { 2u64 } else { 1u64 };
        let dc = lurk_augment_dc(
            snap,
            augment.power_points,
            if dire_stun { 2 } else { 0 },
            "Stunning Attack DC overflow",
        )?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let bonus =
            self.effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Fortitude)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            &context,
            target,
            save.die,
            bonus,
            i64::from(dc),
        );
        facts.push(format!(
            "Stunning Attack Fortitude {} + {bonus} vs DC {dc}: saved {saved}; Dire Stun {dire_stun}, duration {rounds} rounds. Source: {}",
            save.die, save.source
        ));
        if !saved {
            let turn = state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Restore actual turns for Stunning Attack duration",
                    )
                })?
                .turn;
            state.psionics.lurk_stuns.push(StunningFistStun {
                target: target.to_string(),
                applied_turn: turn,
                ends_on_turn: turn
                    .checked_add(rounds)
                    .ok_or_else(|| EngineError::overflow("Stun duration overflow"))?,
                started: state.scene.encounter.seconds,
                ended: None,
                source: format!(
                    "Lurk Stunning Attack, DC {dc}, Dire Stun {dire_stun}, duration {rounds} rounds: {}",
                    augment.source
                ),
            });
            crate::monk_actions::drop_stunned_objects(state, target, &augment.source, true, facts);
        }
        Ok(())
    }

    fn resolve_lurk_unfocusing_strike(
        &self,
        d: &CharacterDraft,
        snap: &CharacterSnapshot,
        target: &str,
        augment: LurkUnfocusing,
        state: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if !state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| !actor.dead)
        {
            return Ok(());
        }
        let save = augment.save.ok_or_else(|| {
            EngineError::missing_evidence(
                "Record current target focus and Will d20 for Unfocusing Strike before resolving this hit",
            )
        })?;
        validate_lurk_save_evidence(
            &save.target,
            save.seconds,
            save.die,
            &save.source,
            target,
            state.scene.encounter.seconds,
            "Unfocusing Strike save evidence is stale or belongs to a different target",
        )?;
        let focused = if target == "self" {
            crate::psionic_focus::focused(state)
        } else {
            let evidence = state
                .psionics
                .external_psionic_focus
                .get(target)
                .ok_or_else(|| EngineError::missing_evidence("Record actual target focus"))?;
            if evidence.seconds != state.scene.encounter.seconds
                || evidence.source.trim().is_empty()
            {
                return Err(EngineError::missing_evidence(
                    "Refresh actual target focus evidence",
                ));
            }
            evidence.focused
        };
        let dc = lurk_augment_dc(snap, augment.power_points, 0, "Unfocusing DC overflow")?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let bonus =
            self.effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            &context,
            target,
            save.die,
            bonus,
            i64::from(dc),
        );
        if !saved {
            if target == "self" {
                state.psionics.psionic_focus = None;
            } else if let Some(evidence) = state.psionics.external_psionic_focus.get_mut(target) {
                evidence.focused = false;
                evidence.seconds = state.scene.encounter.seconds;
                evidence.source = format!("Unfocusing Strike: {}", augment.source);
            }
        }
        facts.push(format!(
            "Unfocusing Strike Will {} + {bonus} vs DC {dc}: saved {saved}; actual prior focus {focused}, focus lost {}. No PP drained or recovery granted. Source: {}",
            save.die,
            !saved && focused,
            save.source
        ));
        Ok(())
    }

    fn resolve_lurk_hit_augments(
        &self,
        d: &CharacterDraft,
        prepared: &super::weapon_attack::PreparedWeaponAttack,
        target: &str,
        amount: i64,
        critical: bool,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<()> {
        if let Some(augment) = commit.lurk.mental_assault.take() {
            if commit
                .state
                .scene
                .actors
                .get(target)
                .is_some_and(|actor| !actor.dead)
            {
                let mental_damage = augment
                    .damage
                    .checked_mul(if critical { 2 } else { 1 })
                    .ok_or_else(|| {
                        EngineError::overflow("Mental Assault critical ability damage overflow")
                    })?;
                crate::ability_damage::apply(
                    d,
                    &mut commit.state,
                    target,
                    &augment.ability,
                    mental_damage,
                    &mut commit.facts,
                )?;
                commit.facts.push(format!(
                    "Mental Assault applied {mental_damage} {} ability damage on the melee hit, critical doubled {critical}, independently of physical DR; {} PP were paid at activation. Source: {}",
                    augment.ability, augment.power_points, augment.source
                ));
            }
        }
        if let Some(augment) = commit.lurk.stygian.take() {
            crate::lurk_drain::resolve_stygian(
                self,
                d,
                &mut commit.state,
                &mut commit.ledger,
                target,
                &augment,
                &mut commit.facts,
            )?;
        }
        if let Some(augment) = commit.lurk.drain.take() {
            crate::lurk_drain::resolve_hit(
                &mut commit.state,
                target,
                amount,
                &augment,
                &mut commit.facts,
            )?;
        }
        if let Some(augment) = commit.lurk.synaptic.take() {
            self.resolve_lurk_synaptic_disconnect(d, &prepared.snap, target, augment, commit)?;
        }
        if let Some(augment) = commit.lurk.stunning.take() {
            self.resolve_lurk_stunning_attack(
                d,
                &prepared.snap,
                target,
                augment,
                &mut commit.state,
                &mut commit.facts,
            )?;
        }
        crate::psionic_focus::refresh(&mut commit.state);
        if let Some(augment) = commit.lurk.unfocusing.take() {
            self.resolve_lurk_unfocusing_strike(
                d,
                &prepared.snap,
                target,
                augment,
                &mut commit.state,
                &mut commit.facts,
            )?;
        }
        Ok(())
    }

    pub(super) fn resolve_weapon_hit_riders(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        hit: &WeaponHitResolution<'_>,
        amount: i64,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<()> {
        let target = &ctx.strike.target;
        if let (Some(attack), Some((recipient, dice, packet_precision))) = (
            commit.queued.burning_link.as_ref(),
            hit.precision.burning_link_packet.as_ref(),
        ) {
            self.apply_burning_link_packet(
                d,
                &mut commit.state,
                crate::ambush::BurningLinkPacket {
                    attack,
                    recipient,
                    dice: *dice,
                    precision: *packet_precision,
                    traits: &hit.traits_outcome.traits,
                    nonlethal: hit.prepared.nonlethal_weapon,
                },
                &mut commit.facts,
            )?;
        }
        if hit.modifiers.smite.effective
            && hit.precision.qualified_sneak_attack > 0
            && self.devoted_inquisitor_available(d)
        {
            self.resolve_devoted_inquisitor(
                d,
                &mut commit.state,
                target,
                commit.queued.inquisitor_save.as_ref(),
                &mut commit.facts,
            )?;
        }
        if let (Some(attack), Some(dice)) =
            (commit.queued.lacerate.as_ref(), hit.precision.lacerate_paid)
        {
            self.resolve_lacerate_hit(
                d,
                &mut commit.state,
                attack,
                dice,
                amount,
                &mut commit.facts,
            )?;
        }
        self.resolve_crippling_strike(
            d,
            &mut commit.state,
            target,
            hit.precision.qualified_sneak_attack,
            amount,
            &mut commit.facts,
        )?;
        self.resolve_lurk_hit_augments(d, hit.prepared, target, amount, hit.crit.critical, commit)?;
        crate::swashbuckler::critical_abilities(
            d,
            &mut commit.state,
            target,
            hit.crit.critical,
            &mut commit.facts,
        )?;
        crate::monk_actions::resolve_declared_blow(
            &mut commit.state,
            &mut commit.ledger,
            d.level_in_class("Monk"),
            target,
            amount > 0,
            &mut commit.facts,
        )?;
        self.resolve_stunning_fist(
            d,
            &mut commit.state,
            &commit.ledger,
            crate::monk_actions::StunningFistHit {
                target,
                damaging_hit: amount > 0,
                unarmed: hit.prepared.unarmed,
                qualifying_sneak: hit.precision.qualified_sneak_attack > 0,
            },
            &mut commit.facts,
        )?;
        if amount > 0
            && hit.precision.sneak_attack > 0
            && d.level_in_class("Spellthief") >= 5
            && d.spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::CursedBlow)
        {
            commit.state.martial_stealth.cursed_blow_opportunity =
                Some(pcgen_core::spelltheft::CursedBlowOpportunity {
                    target: target.clone(),
                    seconds: commit.state.scene.encounter.seconds,
                    sneak_damage: hit.precision.sneak_attack,
                    physical_damage: amount,
                    available_revision: commit.state.revision.checked_add(1).ok_or_else(|| {
                        EngineError::overflow("Cursed Blow event revision overflow")
                    })?,
                });
            commit.facts.push("A native damaging Sneak Attack provides a Cursed Blow follow-up opportunity. No slot has been spent and no curse applied; complete its free-action rider before another committed transition.".into());
        }
        Ok(())
    }
}
