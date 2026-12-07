//! SRD Magic Missile; CAr pp.13-14 Warmage Edge applies to one chosen missile.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody, TargetPath},
    combat::MagicMissileAllocation,
};

pub(crate) fn target_damage(
    state: &ClassPlay,
    casting: &str,
    target: &str,
) -> EngineResult<((i64, i64), bool)> {
    if state.combat.tactics.pending_magic_missiles.get(casting)
        != Some(&state.scene.encounter.seconds)
    {
        return Err(EngineError::rule_failure(
            "Resolve instantaneous Magic Missile in its casting second; missiles cannot be banked",
        ));
    }
    let allocation = state
        .combat
        .tactics
        .magic_missile_allocations
        .get(casting)
        .ok_or_else(|| {
            EngineError::rule_failure(
                "Allocate all Magic Missile targets before any SR check or damage roll",
            )
        })?;
    let cast = state
        .scene
        .cast_effects
        .get(casting)
        .ok_or_else(|| EngineError::invalid_input("Unknown casting"))?;
    if cast.damage_packets.len() != allocation.targets.len()
        || !allocation.targets.iter().any(|id| id == target)
    {
        return Err(EngineError::rule_failure(
            "This target has no allocated missiles or frozen packet data is unavailable",
        ));
    }
    let bounds = allocation
        .targets
        .iter()
        .zip(&cast.damage_packets)
        .filter(|(id, _)| id.as_str() == target)
        .try_fold((0i64, 0i64), |(low, high), (_, packet)| {
            Ok::<_, EngineError>((
                low.checked_add(packet.0)
                    .ok_or_else(|| EngineError::overflow("Missile damage overflow"))?,
                high.checked_add(packet.1)
                    .ok_or_else(|| EngineError::overflow("Missile damage overflow"))?,
            ))
        })?;
    Ok((
        bounds,
        allocation.shielded_targets.contains(target) || crate::shield::active(state, target),
    ))
}

pub(crate) fn finish_if_resolved(state: &mut ClassPlay, casting: &str) {
    let complete = state
        .combat
        .tactics
        .magic_missile_allocations
        .get(casting)
        .is_some_and(|allocation| {
            state.scene.cast_effects.get(casting).is_some_and(|cast| {
                allocation
                    .targets
                    .iter()
                    .all(|target| cast.resolved.contains_key(&format!("0:{target}")))
            })
        });
    if complete {
        if let Some(cast) = state.scene.cast_effects.get_mut(casting) {
            cast.ended = true;
        }
        state.combat.tactics.pending_magic_missiles.remove(casting);
    }
}

impl Engine {
    pub fn allocate_magic_missiles(
        &self,
        d: &CharacterDraft,
        casting: &str,
        allocation: MagicMissileAllocation,
        visible_targets: bool,
        shield_status_resolved: bool,
    ) -> EngineResult<PlayResult> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown Magic Missile casting"))?;
        if !cast.spell.eq_ignore_ascii_case("Magic Missile")
            || cast.ended
            || cast.round != 0
            || !cast.resolved.is_empty()
            || d.class_play
                .combat
                .tactics
                .magic_missile_allocations
                .contains_key(casting)
            || d.class_play
                .combat
                .tactics
                .pending_magic_missiles
                .get(casting)
                != Some(&d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "Allocate this new Magic Missile casting once, before any target defenses",
            ));
        }
        if !visible_targets
            || !shield_status_resolved
            || cast.damage_packets.is_empty()
            || allocation.targets.len() != cast.damage_packets.len()
            || allocation.targets.len() > 5
        {
            return Err(EngineError::invalid_input(
                "Assign every frozen missile once and confirm target visibility and Shield status; the first row selects the missile receiving Edge",
            ));
        }
        let targets = allocation
            .targets
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        if allocation
            .shielded_targets
            .iter()
            .any(|target| !targets.contains(target))
        {
            return Err(EngineError::invalid_input(
                "Shield facts must refer to allocated targets",
            ));
        }
        if allocation
            .source_paths
            .keys()
            .any(|target| !targets.contains(target))
        {
            return Err(EngineError::invalid_input(
                "Source-relative paths must refer to allocated targets",
            ));
        }
        let source = cast.caster_actor.as_deref().unwrap_or("self");
        let origin = d
            .class_play
            .scene
            .actors
            .get(source)
            .ok_or_else(|| EngineError::missing_evidence("Register the original caster"))?;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&cast.spell))
            .ok_or_else(|| EngineError::rule_data("Native spell unavailable"))?;
        let multiplier = if cast
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Enlarge)
        {
            2
        } else {
            1
        };
        let range = crate::targeting::range_feet(
            definition.profile.range,
            cast.caster_level,
            multiplier,
            definition.profile.fixed_range_feet,
        )?
        .ok_or_else(|| EngineError::rule_data("Magic Missile range unavailable"))?;
        for target in &targets {
            let actor = d
                .class_play
                .scene
                .actors
                .get(target.as_str())
                .ok_or_else(|| EngineError::missing_evidence("Register every missile target"))?;
            if actor.dead
                || actor.body == TargetBody::Object
                || crate::targeting::distance(origin, actor) > range
            {
                return Err(EngineError::rule_failure(
                    "Magic Missile requires creature targets within its original caster's range",
                ));
            }
            let path = if source == "self" {
                &actor.path
            } else {
                allocation.source_paths.get(target).ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Supply the actual external caster's path to every distinct missile target",
                    )
                })?
            };
            if !matches!(path, TargetPath::Clear | TargetPath::Obscured) {
                return Err(EngineError::rule_failure(
                    "Missile target requires line of effect from its actual caster",
                ));
            }
            if !self
                .spell_reaches_between_planes(
                    crate::monk_actions::actor_plane(&d.class_play, source),
                    crate::monk_actions::actor_plane(&d.class_play, target),
                    &cast.spell,
                )
                .map_err(EngineError::from_legacy)?
            {
                return Err(EngineError::rule_failure(
                    "Magic Missile cannot reach this target's plane from its original caster",
                ));
            }
            if source == "self" {
                crate::combat::require_confused_spell_target(d, target)
                    .map_err(EngineError::from_legacy)?;
            }
            for other in &targets {
                let other = d
                    .class_play
                    .scene
                    .actors
                    .get(other.as_str())
                    .ok_or_else(|| EngineError::missing_evidence("Register missile targets"))?;
                if crate::targeting::distance(actor, other) > 15 {
                    return Err(EngineError::rule_failure(
                        "No two Magic Missile targets may be more than fifteen feet apart",
                    ));
                }
            }
        }
        let mut state = d.class_play.clone();
        for target in &targets {
            crate::combat::note_confusion_attack(d, &mut state, source, target);
        }
        let mut facts = vec![format!(
            "Magic Missile from {source}, frozen CL {}: {} missiles allocated before SR/damage, first missile carries any frozen Edge; assignments {:?}. Resolve one combined damage packet per target; no attack roll, critical or Entropic Warding check. Allocation spends no additional spell resource.",
            cast.caster_level,
            allocation.targets.len(),
            allocation.targets
        )];
        if source == "self" {
            crate::warlock_skill_invocations::break_walk_unseen(&mut state, &mut facts);
        }
        state
            .combat
            .tactics
            .magic_missile_allocations
            .insert(casting.into(), allocation);
        crate::primitives::sla::finish_checked(state, true, facts)
    }
}
