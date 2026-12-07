//! Ongoing blast effect management: dismissal, Brimstone burning/suppression/extinguishing,
//! and Vitriolic acid ticks.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;
use std::collections::BTreeSet;

fn collect_dismissible_blast_targets(
    state: &ClassPlay,
    casting: &str,
    now: u64,
) -> BTreeSet<String> {
    let mut targets = state
        .combat
        .combat_state
        .effects
        .values()
        .filter(|effect| effect.casting == casting && effect.expires > now)
        .map(|effect| effect.target.clone())
        .collect::<BTreeSet<_>>();
    if let Some(burn) = state
        .combat
        .tactics
        .brimstone_burns
        .get(casting)
        .filter(|burn| burn.expires >= now)
    {
        targets.insert(burn.target.clone());
    }
    if let Some(acid) = state
        .combat
        .tactics
        .vitriolic_acid
        .get(casting)
        .filter(|acid| acid.expires >= now)
    {
        targets.insert(acid.target.clone());
    }
    targets
}

fn sync_suppressed_brimstone(state: &mut ClassPlay) {
    let retained = state
        .combat
        .tactics
        .brimstone_burns
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    state
        .combat
        .tactics
        .suppressed_brimstone
        .retain(|key| retained.contains(key));
}

impl Engine {
    pub fn dismiss_warlock_blast_effect(
        &self,
        d: &CharacterDraft,
        casting: &str,
        standard_available: bool,
        gesture_available: bool,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if !standard_available
            || !gesture_available
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "fascinated", "dazed", "nauseated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Require a capable actor, dismissal gesture and available standard action",
            ));
        }
        let event = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown invocation source"))?;
        if event.source_class.as_deref() != Some("Warlock")
            || event.spell != "Eldritch Blast"
            || event.caster_actor.as_deref().unwrap_or("self") != "self"
        {
            return Err(EngineError::rule_failure(
                "Dismiss only a native blast invocation created by self",
            ));
        }
        let parameters = event
            .native_blast
            .as_ref()
            .filter(|blast| blast.essence.is_some())
            .ok_or_else(|| EngineError::rule_failure("No native essence source"))?;
        let now = d.class_play.scene.encounter.seconds;
        let targets = collect_dismissible_blast_targets(&d.class_play, casting, now);
        if targets.is_empty() {
            return Err(EngineError::rule_failure(
                "This invocation has no ongoing native effect to dismiss",
            ));
        }
        for target in &targets {
            let victim = d.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register the ongoing effect's target")
            })?;
            if crate::targeting::distance(actor, victim) > parameters.range_feet {
                return Err(EngineError::rule_failure(
                    "The invocation effect is outside its original range for dismissal",
                ));
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .combat_state
            .effects
            .retain(|_, effect| effect.casting != casting);
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state.combat.tactics.brimstone_burns.remove(casting);
        state.combat.tactics.suppressed_brimstone.remove(casting);
        state.combat.tactics.vitriolic_acid.remove(casting);
        let mut next_ledger = d.encounter_ledger.clone();
        super::ledger::clear_dismissed_blast_from_ledger(
            &mut next_ledger,
            casting,
            state.scene.encounter.seconds,
        )?;
        crate::primitives::sla::finish_ledger_checked(
            state,
            next_ledger,
            true,
            vec![format!(
                "Invocation source {casting} dismissed with a standard action and gesture; its ongoing native conditions, burning and Vitriolic acid end without reversing damage or affecting other sources. Prior forced displacement, prone status and energy-drain consequences are not undone by this operation"
            )],
        )
    }

    pub fn resolve_brimstone_burning(
        &self,
        d: &CharacterDraft,
        target: &str,
        dice: [u32; 2],
        massive: Option<u32>,
    ) -> EngineResult<PlayResult> {
        if dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(EngineError::invalid_input("Supply two burning d6 results"));
        }
        let now = d.class_play.scene.encounter.seconds;
        if !d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .values()
            .any(|burn| burn.target == target && burn.next_tick <= now && burn.expires >= now)
        {
            return Err(EngineError::rule_failure(
                "No due active Brimstone burn for this target",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(&mut next_ledger, now)?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let target_actor = pcgen_core::mechanisms::ActorId::new(target);
        if super::ledger::is_warlock_lockout_active(
            &next_ledger,
            &self_actor,
            super::ledger::BRIMSTONE_LOCKOUT_KIND,
            Some(&target_actor),
        ) || d
            .class_play
            .combat
            .tactics
            .brimstone_last_damage
            .get(target)
            .is_some_and(|at| now.saturating_sub(*at) < 6)
        {
            return Err(EngineError::rule_failure(
                "This target already resolved Brimstone burning within the current six-second interval",
            ));
        }
        let protections = self.encounter_protections(d, target)?;
        let protections = crate::spellthief_resistance::energy_protection(d, target, &protections);
        let mut facts = vec![
            "Resolve one shared 2d6 Brimstone burning packet; overlapping sources do not add damage"
                .into(),
        ];
        let active = d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .iter()
            .any(|(key, burn)| {
                burn.target == target
                    && burn.next_tick <= now
                    && burn.expires >= now
                    && !d
                        .class_play
                        .combat
                        .tactics
                        .suppressed_brimstone
                        .contains(key)
            });
        let damage = if active {
            crate::encounter_health::energy_after_resistance(
                &protections,
                pcgen_core::magic::Energy::Fire,
                dice.iter().map(|die| i64::from(*die)).sum(),
                &mut facts,
            )
        } else {
            facts.push(
                "All due Brimstone sources are suppressed: no damage; duration still elapses and no suppressed damage is banked"
                    .into(),
            );
            0
        };
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .brimstone_last_damage
            .insert(target.into(), now);
        for burn in state
            .combat
            .tactics
            .brimstone_burns
            .values_mut()
            .filter(|burn| burn.target == target && burn.next_tick <= now)
        {
            burn.next_tick = now
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Burn tick overflow"))?;
        }
        state
            .combat
            .tactics
            .brimstone_burns
            .retain(|_, burn| burn.expires > now);
        sync_suppressed_brimstone(&mut state);
        if damage > 0 {
            crate::encounter_health::apply_damage_concentration(
                self,
                d,
                &mut state,
                crate::encounter_health::DamagePacket {
                    target,
                    damage,
                    massive,
                    fort: self.effective_save_bonus(
                        d,
                        target,
                        pcgen_core::magic::SaveKind::Fortitude,
                    )?,
                },
                true,
                &mut facts,
            )?;
        }
        super::sync_warlock_blast_to_ledger(&state, &mut next_ledger)?;
        crate::primitives::sla::finish_ledger_checked(state, next_ledger, true, facts)
    }

    pub fn record_brimstone_suppression(
        &self,
        d: &CharacterDraft,
        casting: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let burn = d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown Brimstone burning source"))?;
        if burn.expires < d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure(
                "This Brimstone source has expired",
            ));
        }
        let mut state = d.class_play.clone();
        if suppressed {
            state
                .combat
                .tactics
                .suppressed_brimstone
                .insert(casting.into());
        } else {
            state.combat.tactics.suppressed_brimstone.remove(casting);
        }
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Brimstone burning source {casting}: suppression {suppressed}; expiration unchanged"
            )],
        )
    }

    pub fn extinguish_brimstone(
        &self,
        d: &CharacterDraft,
        full_round_available: bool,
    ) -> EngineResult<PlayResult> {
        self.extinguish_actor_brimstone(d, "self", full_round_available)
    }

    pub fn extinguish_actor_brimstone(
        &self,
        d: &CharacterDraft,
        target: &str,
        full_round_available: bool,
    ) -> EngineResult<PlayResult> {
        if target == "self" {
            crate::native_charge::require_ordinary_action(d)?;
            crate::monk_actions::require_action_available(d)?;
        }
        let actor =
            d.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register the acting burning target")
            })?;
        if !full_round_available
            || actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, target, "unconscious")
            || [
                "paralyzed",
                "panicked",
                "fascinated",
                "stunned",
                "dazed",
                "nauseated",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name))
        {
            return Err(EngineError::rule_failure(
                "A capable actor and available full-round action are required to extinguish its own Brimstone flames",
            ));
        }
        let mut state = d.class_play.clone();
        if !state
            .combat
            .tactics
            .brimstone_burns
            .values()
            .any(|burn| burn.target == target && burn.expires >= state.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "The acting target has no unexpired Brimstone flames",
            ));
        }
        if target == "self" {
            crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        }
        state
            .combat
            .tactics
            .brimstone_burns
            .retain(|_, burn| burn.target != target);
        sync_suppressed_brimstone(&mut state);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "{target} used its own full-round action to extinguish all Brimstone flames; no additional Reflex save required"
            )],
        )
    }

    pub fn resolve_vitriolic_acid(
        &self,
        d: &CharacterDraft,
        casting: &str,
        dice: [u32; 2],
        massive: Option<u32>,
    ) -> EngineResult<PlayResult> {
        if dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(EngineError::invalid_input(
                "Supply two Vitriolic acid d6 results",
            ));
        }
        let acid = d
            .class_play
            .combat
            .tactics
            .vitriolic_acid
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown Vitriolic acid source"))?;
        let now = d.class_play.scene.encounter.seconds;
        if now < acid.next_tick || now > acid.expires {
            return Err(EngineError::rule_failure(
                "Resolve a due unexpired Vitriolic acid tick",
            ));
        }
        let protections = self.encounter_protections(d, &acid.target)?;
        let protections =
            crate::spellthief_resistance::energy_protection(d, &acid.target, &protections);
        let mut facts = vec![format!(
            "Vitriolic source {casting}: subsequent 2d6 acid packet, no attack roll, saving throw or spell resistance"
        )];
        let damage = crate::encounter_health::energy_after_resistance(
            &protections,
            pcgen_core::magic::Energy::Acid,
            dice.iter().map(|die| i64::from(*die)).sum(),
            &mut facts,
        );
        let mut state = d.class_play.clone();
        if now == acid.expires {
            state.combat.tactics.vitriolic_acid.remove(casting);
        } else {
            state
                .combat
                .tactics
                .vitriolic_acid
                .get_mut(casting)
                .ok_or_else(|| EngineError::rule_failure("Acid source unavailable"))?
                .next_tick = now
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Vitriolic tick overflow"))?;
        }
        if damage > 0 {
            crate::encounter_health::apply_damage_concentration(
                self,
                d,
                &mut state,
                crate::encounter_health::DamagePacket {
                    target: &acid.target,
                    damage,
                    massive,
                    fort: self.effective_save_bonus(
                        d,
                        &acid.target,
                        pcgen_core::magic::SaveKind::Fortitude,
                    )?,
                },
                true,
                &mut facts,
            )?;
        }
        crate::primitives::sla::finish_checked(state, true, facts)
    }
}
