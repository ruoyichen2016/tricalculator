//! Delivered spell defense entry points, delivery preparation, and phase
//! orchestration across resistance, saving throws, and damage commitment.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError};
use pcgen_core::class_play::*;

pub(super) struct PreparedDelivery<'a> {
    pub(super) cast: CastEffect,
    pub(super) source: String,
    pub(super) event_key: String,
    pub(super) missile_shielded: bool,
    pub(super) actor: &'a SceneActor,
}

impl Engine {
    pub fn resolve_spell_defenses(
        &self,
        d: &CharacterDraft,
        casting: &str,
        r: &DefenseRequest,
    ) -> Result<PlayResult, String> {
        if d.class_play.scene.encounter.combat.contains_key(&r.target)
            && d.class_play
                .scene
                .cast_effects
                .get(casting)
                .is_some_and(|cast| {
                    cast.native_ranged_attack_required
                        && !(cast.round > 0
                            && crate::single_ray::attached_recurring(cast, &r.target))
                })
        {
            return Err(EngineError::rule_failure(
                "This native ray requires its attack delivery before target defenses; direct defense resolution cannot bypass the attack roll",
            )
            .into());
        }
        if d.class_play
            .scene
            .cast_effects
            .get(casting)
            .is_some_and(|c| c.requires_touch)
        {
            return Err(EngineError::rule_failure(
                "Touch delivery requires the held-charge attack form; it cannot bypass contact or discharge",
            )
            .into());
        }
        self.resolve_delivered_spell(d, casting, r, false)
    }

    pub(crate) fn resolve_delivered_spell(
        &self,
        d: &CharacterDraft,
        casting: &str,
        r: &DefenseRequest,
        critical: bool,
    ) -> Result<PlayResult, String> {
        if !crate::animal_companion::shared_delivery_active(&d.class_play, casting) {
            let mut state = d.class_play.clone();
            crate::animal_companion::refresh_shared_spells(&mut state);
            return crate::feature_resolution::finish(
                state,
                false,
                vec![
                    "Shared delivery is ended or its continuing proximity link is broken; no target save, spell effect or HP change is resolved and no casting cost is refunded."
                        .into(),
                ],
            );
        }
        let freedom_context = self.scout_freedom_context(d);
        let effective_state = freedom_context
            .as_ref()
            .map(|draft| &draft.class_play)
            .unwrap_or(&d.class_play);

        let mut prepared = self.prepare_spell_delivery(d, casting, r, critical)?;
        if prepared.missile_shielded {
            return resolve_shielded_magic_missile(
                d,
                casting,
                &prepared.cast,
                &prepared.event_key,
                r,
            );
        }

        let mut facts = vec![format!(
            "{} / {} / {}: spell defenses and HP",
            casting, prepared.cast.spell, r.target
        )];

        let ctx =
            self.validate_defense_inputs(d, casting, &mut prepared.cast, r, prepared.actor)?;
        let mut sr = super::resistance::check_cached_sr_and_spell_immunity(
            d,
            &prepared.cast,
            &ctx.rule,
            &ctx.defense,
            &ctx.protections,
            &prepared.source,
            r,
            &mut facts,
        )?;
        self.apply_target_immunities(d, &prepared.cast, r, &ctx, &mut sr.resisted, &mut facts);
        self.resolve_active_spell_resistance(
            d,
            &prepared.cast,
            &ctx.rule,
            &ctx.defense,
            &ctx.protections,
            &prepared.source,
            r,
            &mut sr,
            &mut facts,
        )?;

        let (saving_context, saved) = self.resolve_saving_throw(
            d,
            casting,
            &prepared.cast,
            &prepared.event_key,
            &prepared.source,
            &ctx.rule,
            &ctx.protections,
            sr.resisted,
            r,
            &mut facts,
        )?;
        let (effect, absorption) = self.classify_defense_outcome(
            d,
            &saving_context,
            casting,
            &prepared.cast,
            &ctx.rule,
            prepared.actor,
            &ctx.protections,
            sr.resisted,
            saved,
            r,
            &mut facts,
        )?;

        let damage_res = self.resolve_spell_damage(
            d,
            effective_state,
            casting,
            &prepared.cast,
            &ctx.protections,
            r,
            effect,
            critical,
            ctx.chill_undead,
            &mut facts,
        )?;

        self.commit_delivered_spell(
            d,
            absorption.unwrap_or(saving_context.class_play),
            casting,
            &prepared,
            &ctx.rule,
            &sr,
            r,
            saved,
            effect,
            damage_res,
            facts,
        )
    }

    fn prepare_spell_delivery<'a>(
        &self,
        d: &'a CharacterDraft,
        casting: &str,
        r: &DefenseRequest,
        critical: bool,
    ) -> Result<PreparedDelivery<'a>, String> {
        let mut cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting"))?
            .clone();
        crate::spell_resistance::scope_cloaked_casting(&mut cast, &r.target);
        let missile_shielded = if cast.spell.eq_ignore_ascii_case("Magic Missile") {
            let (bounds, shielded) =
                crate::magic_missile::target_damage(&d.class_play, casting, &r.target)?;
            cast.damage_bounds = Some(bounds);
            shielded
        } else {
            false
        };
        if cast.spell.eq_ignore_ascii_case("Hail of Stone") {
            let area = d
                .class_play
                .arcane
                .hail_of_stone_areas
                .get(casting)
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Freeze Hail of Stone's affected cylinder recipients before defenses",
                    )
                })?;
            if area.seconds != d.class_play.scene.encounter.seconds
                || !area.recipients.contains(&r.target)
            {
                return Err(EngineError::rule_failure(
                    "This target was not in the instantaneous Hail of Stone recipient set",
                )
                .into());
            }
        }
        let source = cast
            .caster_actor
            .as_deref()
            .unwrap_or(match &cast.origin {
                EffectOrigin::Spell => "self",
                EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
            })
            .to_string();
        self.require_familiar_spell_target(d, &cast.spell, &source, &r.target)?;
        let touch_origin = d
            .class_play
            .companions
            .familiar_touch_designation
            .as_ref()
            .filter(|designation| cast.requires_touch && designation.casting == casting)
            .map(|designation| designation.familiar.as_str());
        if let Some(origin) = touch_origin {
            if !crate::hexblade_familiar::ordinary_profile_active(&d.class_play, origin)
                || d.class_play
                    .scene
                    .actors
                    .get(origin)
                    .is_none_or(|actor| actor.dead)
            {
                return Err(EngineError::rule_failure(
                    "Designated familiar delivery origin is no longer an active ordinary familiar",
                )
                .into());
            }
        }
        let source_plane = if let Some(origin) = touch_origin {
            crate::monk_actions::actor_plane(&d.class_play, origin)
        } else {
            d.class_play
                .scene
                .casting_planes
                .get(casting)
                .copied()
                .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, &source))
        };
        let target_plane = crate::monk_actions::actor_plane(&d.class_play, &r.target);
        // A recurring effect already bound to its victim travels with that
        // victim. Planar reach is checked when establishing the effect.
        let already_attached =
            cast.round > 0 && cast.bound_target.as_deref() == Some(r.target.as_str());
        if !already_attached
            && !self.spell_reaches_between_planes(source_plane, target_plane, &cast.spell)?
        {
            return Err(EngineError::rule_failure(
                "This spell cannot affect the target across the Material/Ethereal boundary",
            )
            .into());
        }
        if critical {
            if let Some(pcgen_core::combat::TouchImpact::Enervation {
                critical_multiplier,
            }) = &mut cast.impact
            {
                *critical_multiplier = 2;
            }
            cast.damage_bounds = cast.damage_bounds.map(|(a, b)| (a * 2, b * 2));
            if let Some(pcgen_core::combat::TouchImpact::Chill { strength_damage }) =
                &mut cast.impact
            {
                *strength_damage *= 2;
            }
        }
        if cast.ended || cast.round >= cast.rounds {
            return Err(EngineError::rule_failure("This casting has ended").into());
        }
        if cast.bound_target.as_ref().is_some_and(|t| t != &r.target) {
            return Err(EngineError::rule_failure(
                "Recurring damage remains attached to the original hit target",
            )
            .into());
        }
        let event_key = if cast.requires_touch {
            format!("touch-{}:{}", cast.contact_sequence, r.target)
        } else {
            format!("{}:{}", cast.round, r.target)
        };
        let ward_key = format!("{casting}:{event_key}");
        if d.class_play
            .combat
            .tactics
            .external_ranged_spell_wards
            .get(&ward_key)
            == Some(&true)
            && !d
                .class_play
                .combat
                .tactics
                .entropic_ranged_spell_checks
                .contains_key(&ward_key)
        {
            return Err(EngineError::rule_failure(
                "Resolve the incoming ranged spell's frozen Entropic Warding check before target defenses",
            )
            .into());
        }
        if cast.resolved.contains_key(&event_key) {
            return Err(EngineError::rule_failure(
                "This target already resolved this round; advance the effect before its next damage tick",
            )
            .into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown scene actor"))?;
        Ok(PreparedDelivery {
            cast,
            source,
            event_key,
            missile_shielded,
            actor,
        })
    }
}

fn resolve_shielded_magic_missile(
    d: &CharacterDraft,
    casting: &str,
    cast: &CastEffect,
    event_key: &str,
    r: &DefenseRequest,
) -> Result<PlayResult, String> {
    let mut state = d.class_play.clone();
    let mut facts = vec![format!(
        "{casting}: the recorded Shield effect blocks every Magic Missile assigned to {}; no SR check or damage is required",
        r.target
    )];
    state
        .scene
        .cast_effects
        .get_mut(casting)
        .ok_or_else(|| EngineError::rule_failure("Casting disappeared"))?
        .resolved
        .insert(
            event_key.to_string(),
            DefenseOutcome {
                resisted: false,
                saved: None,
                damage: Some(0),
                effect: "shielded".into(),
                facts: facts.clone(),
            },
        );
    crate::magic_missile::finish_if_resolved(&mut state, casting);
    crate::loyal_death::close_untriggered_spell(
        &mut state,
        casting,
        event_key,
        "Shield prevented the assigned Magic Missile damage",
        &mut facts,
    );
    state
        .scene
        .spell_defense_times
        .entry(casting.into())
        .or_default()
        .insert(
            format!("{}:{}", cast.round, r.target),
            state.scene.encounter.seconds,
        );
    crate::feature_resolution::finish(state, true, facts)
}
