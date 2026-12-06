//! PHB II p.13: self-only brass/copper/silver spell-like adaptation transactions.
#[path = "aura_concurrency.rs"]
pub mod aura_concurrency;

use crate::{
    class_play::PlayResult, dragon_aura::validate_adaptation_sharing_recipients_checked,
    primitives::sla::finish_checked, CharacterDraft, CharacterSnapshot, Engine, EngineError,
    EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    dragon_aura::{DraconicAdaptation, DraconicAdaptationEffect},
};
pub(crate) use pcgen_engine_core::play_queries::dragon_adaptation::{
    active, active_for, magic_suppressed, ongoing,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy)]
pub struct SpiderClimbRequest {
    pub source: pcgen_core::movement::SpiderClimbSource,
    pub surface: pcgen_core::movement::SpiderClimbSurface,
    pub distance_feet: u32,
    pub both_hands_free: bool,
    pub running: bool,
    pub movement_interruptions_resolved: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DraconicFeatherFallRequest<'a> {
    pub free_fall_confirmed: bool,
    pub load_confirmed: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

pub(crate) struct DraconicSlaTiming<'a> {
    pub spell_level: u32,
    pub defensive_die: Option<u32>,
    pub defensive_event: String,
    pub defensive_source: String,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    pub immediate_action: bool,
    pub has_recipients: bool,
    pub discharge_reason: &'static str,
}

pub(crate) fn draconic_sla_cl_and_dc_checked(
    engine: &Engine,
    d: &CharacterDraft,
    spell_level: u32,
) -> EngineResult<(i32, i32, CharacterSnapshot)> {
    let snapshot = engine.evaluate(d);
    if !snapshot.is_available() {
        return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
    }
    let raw_level = i32::try_from(d.level_in_class("Dragon Shaman"))
        .map_err(|_| EngineError::overflow("Caster level overflow"))?;
    let cl = crate::spellthief::hampered_caster_level(&d.class_play, "self", raw_level)
        .map_err(EngineError::from_legacy)?;
    let cha = *snapshot
        .stats
        .get("CHA")
        .ok_or_else(|| EngineError::rule_data("Charisma unavailable"))?;
    let dc = 10 + spell_level as i32 + (cha - 10).div_euclid(2);
    Ok((cl, dc, snapshot))
}

pub(crate) fn resolve_draconic_sla_checks_checked(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    timing: &DraconicSlaTiming<'_>,
    after_defensive_fact: Option<String>,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let mut passed = if let Some(die) = timing.defensive_die {
        engine
            .actual_concentration_total(
                d,
                state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &timing.defensive_event,
                    source: &timing.defensive_source,
                    combat_casting: true,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?
            >= 15 + i64::from(timing.spell_level)
    } else {
        true
    };
    if let Some(fact) = after_defensive_fact {
        facts.push(fact.replace("{passed}", &passed.to_string()));
    }
    passed &= engine
        .resolve_sla_activation_injuries(d, state, timing.spell_level, timing.injuries, facts)
        .map_err(EngineError::from_legacy)?;
    passed &= engine
        .resolve_sla_environment_checks(d, state, timing.spell_level, timing.environment, facts)
        .map_err(EngineError::from_legacy)?;
    if timing.immediate_action {
        passed &= engine
            .resolve_grappled_casting_check(d, state, i64::from(timing.spell_level), facts)
            .map_err(EngineError::from_legacy)?;
        crate::reactive_actions::spend_immediate(state).map_err(EngineError::from_legacy)?;
    } else {
        crate::reactive_actions::spend_standard_action(state).map_err(EngineError::from_legacy)?;
        passed &= engine
            .resolve_grappled_casting_check(d, state, i64::from(timing.spell_level), facts)
            .map_err(EngineError::from_legacy)?;
        if timing.has_recipients {
            crate::reactive_actions::spend_swift(state).map_err(EngineError::from_legacy)?;
        }
    }
    crate::touch_charges::discharge(state, timing.discharge_reason);
    crate::concentration::end_detection_concentration(state);
    Ok(passed)
}

pub(crate) fn record_draconic_sla_base_casting_checked(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    spell: &str,
    cl: i32,
    dc: i32,
    missing_err: &'static str,
) -> EngineResult<String> {
    let key = engine
        .record_spell_effect(
            d,
            state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell,
                cl,
                dc,
                damage: None,
                use_feats: false,
                metamagic: &[],
            },
        )
        .map_err(EngineError::from_legacy)?;
    let creature_type = engine
        .magical_creature_type(d, "self")
        .map_err(EngineError::from_legacy)?;
    let cast = state
        .scene
        .cast_effects
        .get_mut(&key)
        .ok_or_else(|| EngineError::rule_failure(missing_err))?;
    cast.origin = pcgen_core::class_play::EffectOrigin::SpellLike {
        actor_id: "self".into(),
        creature_type,
    };
    cast.source_class = Some("Dragon Shaman".into());
    cast.requires_touch = false;
    Ok(key)
}

pub(crate) fn dispel_candidates(state: &ClassPlay, target: &str) -> Vec<(i32, String)> {
    state
        .draconic
        .draconic_adaptation_effects
        .iter()
        .filter(|(key, effect)| effect.target == target && ongoing(state, key, effect))
        .filter_map(|(key, _)| {
            state
                .scene
                .cast_effects
                .get(key)
                .map(|cast| (cast.caster_level, key.clone()))
        })
        .collect()
}

pub(crate) fn end_delivery(state: &mut ClassPlay, casting: &str, target: &str) {
    if !state
        .draconic
        .draconic_adaptation_effects
        .get(casting)
        .is_some_and(|effect| effect.target == target)
    {
        return;
    }
    let mut ended = vec![casting.to_owned()];
    ended.extend(
        state
            .draconic
            .draconic_adaptation_effects
            .iter()
            .filter(|(_, effect)| effect.shared_from.as_deref() == Some(casting))
            .map(|(key, _)| key.clone()),
    );
    for key in ended {
        if let Some(effect) = state.draconic.draconic_adaptation_effects.get_mut(&key) {
            effect.sharing_rescinded = true;
        }
        if let Some(cast) = state.scene.cast_effects.get_mut(&key) {
            cast.ended = true;
        }
    }
}

pub(crate) fn end_feather_fall_on_landing(state: &mut ClassPlay) {
    let keys = state
        .draconic
        .draconic_adaptation_effects
        .iter()
        .filter(|(_, effect)| {
            effect.target == "self" && effect.adaptation == DraconicAdaptation::FeatherFall
        })
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    for key in keys {
        end_delivery(state, &key, "self");
    }
}

pub(crate) fn require_descent_clock(state: &ClassPlay, next: u64) -> EngineResult<()> {
    if state
        .draconic
        .draconic_feather_descents
        .iter()
        .any(|descent| descent.ended.is_none() && next > descent.settled_at)
    {
        return Err(EngineError::rule_failure(
            "Advance the active Feather Fall descent explicitly, or record its actual interruption before advancing the general clock",
        ));
    }
    Ok(())
}

struct RecordedAdaptationSpec<'a> {
    adaptation: DraconicAdaptation,
    spell: &'a str,
    cl: i32,
    dc: i32,
    recipients: &'a BTreeSet<String>,
}

impl Engine {
    fn record_self_and_shared_adaptation_checked(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        spec: RecordedAdaptationSpec<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<Vec<String>> {
        let mut castings = Vec::new();
        let casting = record_draconic_sla_base_casting_checked(
            self,
            d,
            state,
            spec.spell,
            spec.cl,
            spec.dc,
            "Adaptation casting unavailable",
        )?;
        castings.push(casting.clone());
        let event = state
            .scene
            .cast_effects
            .get_mut(&casting)
            .ok_or_else(|| EngineError::rule_failure("Adaptation casting unavailable"))?;
        event.bound_target = Some("self".into());
        event.defense = Some(pcgen_core::magic::SpellDefenseRule {
            save: pcgen_core::magic::SaveKind::Will,
            on_save: pcgen_core::magic::SaveEffect::Negates,
            harmless: true,
            spell_resistance: true,
        });
        let duration = if spec.adaptation == DraconicAdaptation::EndureElements {
            86400
        } else {
            u64::try_from(spec.cl)
                .map_err(|_| EngineError::rule_failure("Negative caster level"))?
                .checked_mul(600)
                .ok_or_else(|| EngineError::overflow("Duration overflow"))?
        };
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(duration)
            .ok_or_else(|| EngineError::overflow("Duration overflow"))?;
        state.draconic.draconic_adaptation_effects.insert(
            casting.clone(),
            DraconicAdaptationEffect {
                adaptation: spec.adaptation,
                expires,
                target: "self".into(),
                shared_from: None,
                sharing_rescinded: false,
            },
        );
        for (index, target) in spec.recipients.iter().enumerate() {
            let shared_key = format!("{casting}:adaptation-share:{index}");
            let mut shared = state
                .scene
                .cast_effects
                .get(&casting)
                .ok_or_else(|| {
                    EngineError::rule_failure("Original adaptation casting unavailable")
                })?
                .clone();
            shared.bound_target = Some(target.clone());
            shared.resolved.clear();
            shared.sr_results.clear();
            state.scene.cast_effects.insert(shared_key.clone(), shared);
            castings.push(shared_key.clone());
            let plane = crate::monk_actions::actor_plane(state, "self");
            state.scene.casting_planes.insert(shared_key.clone(), plane);
            state.draconic.draconic_adaptation_effects.insert(
                shared_key.clone(),
                DraconicAdaptationEffect {
                    adaptation: spec.adaptation,
                    expires,
                    target: target.clone(),
                    shared_from: Some(casting.clone()),
                    sharing_rescinded: false,
                },
            );
            facts.push(format!(
                "Sharing recipient {target}: {shared_key}; same CL/DC/expiry, defenses pending. Resolve harmless Will/SR normally before benefit; no additional action or spell resource."
            ));
        }
        facts.push(format!(
            "Self adaptation recorded as {casting}, expires at second {expires}. Dispel ends this source; suppression does not stop its clock. Repeated effects do not add climb speed or temperature protection."
        ));
        Ok(castings)
    }

    pub fn begin_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        casting: &str,
        height_feet: u32,
    ) -> EngineResult<PlayResult> {
        if height_feet == 0
            || d.class_play
                .draconic
                .draconic_feather_descents
                .iter()
                .any(|descent| descent.ended.is_none() || descent.casting == casting)
        {
            return Err(EngineError::rule_failure(
                "Record a positive remaining fall height, with no open descent and no replay of this casting's descent",
            ));
        }
        let effect = d
            .class_play
            .draconic
            .draconic_adaptation_effects
            .get(casting)
            .filter(|effect| {
                effect.target == "self"
                    && effect.adaptation == DraconicAdaptation::FeatherFall
                    && effect.shared_from.is_none()
            })
            .ok_or_else(|| {
                EngineError::invalid_input("Select the actual self Feather Fall casting")
            })?;
        if !ongoing(&d.class_play, casting, effect)
            || magic_suppressed(&d.class_play, "self")
            || !d
                .class_play
                .draconic
                .draconic_adaptation_activations
                .iter()
                .any(|attempt| {
                    attempt.passed
                        && attempt.seconds == d.class_play.scene.encounter.seconds
                        && attempt.castings.iter().any(|key| key == casting)
                })
        {
            return Err(EngineError::rule_failure(
                "Begin descent at the successful unsuppressed activation's actual time; older unrecorded travel cannot be reconstructed",
            ));
        }
        let mut state = d.class_play.clone();
        state.draconic.draconic_feather_descents.push(
            pcgen_core::dragon_aura::DraconicFeatherDescent {
                casting: casting.into(),
                started: state.scene.encounter.seconds,
                settled_at: state.scene.encounter.seconds,
                height_feet,
                remaining_feet: height_feet,
                ended: None,
            },
        );
        finish_checked(
            state,
            true,
            vec![format!(
                "Feather Fall descent begun from actual remaining height {height_feet} feet, source {casting}; no additional action or activation. General clock advancement now requires explicit descent settlement."
            )],
        )
    }

    pub fn interrupt_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the actual descent interruption, suppression, collision or change of movement",
            ));
        }
        let mut state = d.class_play.clone();
        let descent = state
            .draconic
            .draconic_feather_descents
            .iter_mut()
            .find(|descent| descent.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active Feather Fall descent"))?;
        if descent.settled_at != state.scene.encounter.seconds {
            return Err(EngineError::rule_failure(
                "Settle elapsed descent before recording an interruption",
            ));
        }
        let remaining = descent.remaining_feet;
        descent.ended = Some(source.trim().into());
        finish_checked(
            state,
            true,
            vec![format!(
                "Feather Fall trajectory interrupted: {source}; actual remaining height {remaining} feet retained. No landing, falling damage or elapsed travel was invented. The spell's separate suppression/expiration remains; resolve residual normal falling or changed movement separately."
            )],
        )
    }

    pub fn advance_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        seconds: u32,
    ) -> EngineResult<PlayResult> {
        if seconds == 0 {
            return Err(EngineError::invalid_input(
                "Descent advancement requires positive actual elapsed seconds",
            ));
        }
        let index = d
            .class_play
            .draconic
            .draconic_feather_descents
            .iter()
            .position(|descent| descent.ended.is_none())
            .ok_or_else(|| {
                EngineError::rule_failure("Begin the actual Feather Fall descent first")
            })?;
        let descent = &d.class_play.draconic.draconic_feather_descents[index];
        let effect = d
            .class_play
            .draconic
            .draconic_adaptation_effects
            .get(&descent.casting)
            .ok_or_else(|| EngineError::rule_failure("Original Feather Fall effect unavailable"))?;
        if descent.settled_at != d.class_play.scene.encounter.seconds
            || !ongoing(&d.class_play, &descent.casting, effect)
            || magic_suppressed(&d.class_play, "self")
        {
            return Err(EngineError::rule_failure(
                "The original descent source is no longer active; record its actual interruption and resolve remaining movement separately",
            ));
        }
        let next = descent
            .settled_at
            .checked_add(u64::from(seconds))
            .ok_or_else(|| EngineError::overflow("Descent clock overflow"))?;
        let landing_seconds = u64::from(descent.remaining_feet)
            .checked_add(9)
            .ok_or_else(|| EngineError::overflow("Landing interval overflow"))?
            / 10;
        if u64::from(seconds) > landing_seconds || next > effect.expires {
            return Err(EngineError::rule_failure(
                "Advance no farther than the next landing or original expiration boundary",
            ));
        }
        let distance = u64::from(seconds)
            .checked_mul(10)
            .ok_or_else(|| EngineError::overflow("Descent distance overflow"))?;
        let landed = distance >= u64::from(descent.remaining_feet);
        if landed && next == effect.expires {
            return Err(EngineError::needs_ruling(
                "Landing coincides with expiration; record the table's actual simultaneous-event ordering outside this trajectory path",
            ));
        }
        // Only this operation temporarily releases the generic clock guard. It
        // restores the original history before returning any state to commit.
        let mut shadow = d.clone();
        shadow.class_play.draconic.draconic_feather_descents[index].ended =
            Some("Internal descent clock advancement".into());
        let mut result = self
            .advance_ability_time(&shadow, seconds)
            .map_err(EngineError::from_legacy)?;
        let mut settled = descent.clone();
        settled.settled_at = next;
        settled.remaining_feet = settled.remaining_feet.saturating_sub(
            u32::try_from(distance.min(u64::from(settled.remaining_feet)))
                .map_err(|_| EngineError::overflow("Descent distance overflow"))?,
        );
        if landed {
            settled.ended = Some("Landed under Feather Fall".into());
            end_feather_fall_on_landing(&mut result.state);
        } else if next == effect.expires {
            settled.ended = Some("Original Feather Fall duration expired before landing".into());
        }
        result.state.draconic.draconic_feather_descents[index] = settled.clone();
        result.facts.push(format!(
            "Feather Fall source {}: advanced {seconds} seconds at 10 feet/second (60 feet/round), remaining height {} feet; landed {landed}. Protected landing takes no damage and ends self sources. If expired in midair, resolve a normal fall from the remaining height; no new activation or action was charged.",
            descent.casting, settled.remaining_feet
        ));
        Ok(result)
    }

    pub fn require_draconic_adaptation_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.draconic.draconic_feather_descents
            != after.class_play.draconic.draconic_feather_descents
        {
            return Err(EngineError::rule_failure(
                "Use actual Feather Fall descent operations instead of rewriting elapsed travel and landing evidence",
            ));
        }
        if before.class_play.draconic.draconic_adaptation_activations
            != after.class_play.draconic.draconic_adaptation_activations
        {
            return Err(EngineError::rule_failure(
                "Use actual Draconic Adaptation activation operations instead of rewriting committed attempt history",
            ));
        }
        Ok(())
    }

    pub fn record_draconic_adaptation_suppression_source(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Select a registered recipient and identify the actual magic-suppression source",
            ));
        }
        let mut state = d.class_play.clone();
        let source = source.trim();
        if suppressed {
            state
                .draconic
                .draconic_adaptation_suppression_sources
                .entry(target.into())
                .or_default()
                .insert(source.into());
        } else {
            let sources = state
                .draconic
                .draconic_adaptation_suppression_sources
                .get_mut(target)
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "This recipient has no source-specific suppression record",
                    )
                })?;
            if !sources.remove(source) {
                return Err(EngineError::invalid_input(
                    "No matching suppression source on this recipient",
                ));
            }
            if sources.is_empty() {
                state
                    .draconic
                    .draconic_adaptation_suppression_sources
                    .remove(target);
            }
        }
        let blocked = magic_suppressed(&state, target);
        finish_checked(
            state,
            true,
            vec![format!(
                "Adaptation suppression source {source} on {target}: present {suppressed}, magic currently suppressed {blocked}. Other recipients and suppression sources remain independent. Original expiration, prior expenditure and dispel endings remain; extraordinary adaptations are unaffected. Area geometry and source arrival/departure were adjudicated externally."
            )],
        )
    }

    pub fn traverse_spider_climb(
        &self,
        d: &CharacterDraft,
        request: SpiderClimbRequest,
    ) -> EngineResult<PlayResult> {
        let SpiderClimbRequest {
            source,
            surface,
            distance_feet,
            both_hands_free,
            running,
            movement_interruptions_resolved,
        } = request;
        use pcgen_core::movement::{SpiderClimbSource, SpiderClimbTraversal};
        crate::five_foot_step::require_no_step(&d.class_play).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let source_active = match source {
            SpiderClimbSource::DraconicAdaptation => active(d, DraconicAdaptation::SpiderClimb),
            SpiderClimbSource::WarlockSpiderwalk => {
                crate::warlock_skill_invocations::active(d, "Spiderwalk")
            }
        };
        if !source_active || !both_hands_free || running || !movement_interruptions_resolved {
            return Err(EngineError::rule_failure(
                "Spider Climb traversal requires its active source, both hands free, no running and resolved movement interruptions/opportunities",
            ));
        }
        let effective = self.scout_freedom_context(d);
        let context = effective.as_ref().unwrap_or(d);
        let actor = context
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || [
                "unconscious",
                "paralyzed",
                "stunned",
                "dazed",
                "bound",
                "immobilized",
                "fascinated",
            ]
            .iter()
            .any(|name| crate::combat::condition(&context.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "This actor cannot physically traverse the surface",
            ));
        }
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(EngineError::rule_failure(
                "Confused movement needs its dedicated behavior and route resolution",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Begin the actual own turn before climbing"))?
            .turn;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot.movement.get("climb").copied().unwrap_or(0).min(20);
        if distance_feet == 0 || distance_feet > speed {
            return Err(EngineError::invalid_input(
                "One Spider Climb move cannot exceed the source's current climb speed, at most 20 feet",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state).map_err(EngineError::from_legacy)?;
        state
            .combat
            .spider_climb_traversals
            .push(SpiderClimbTraversal {
                source,
                surface,
                distance_feet,
                own_turn: turn,
                seconds: state.scene.encounter.seconds,
            });
        crate::five_foot_step::note_movement(&mut state);
        finish_checked(
            state,
            true,
            vec![format!(
                "{source:?}: traversed {distance_feet} feet along {surface:?}, one actual move action, no Climb check required. Both hands remain free; no running. Retains Dexterity to AC and grants opponents no special climbing attack bonus. This records traversed progress; update scene position/elevation separately. Independent hazards and interruptions are not negated."
            )],
        )
    }

    pub fn record_draconic_adaptation_magic_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.draconic.draconic_adaptation_magic_suppressed = suppressed;
        finish_checked(
            state,
            true,
            vec![format!(
                "Legacy self adaptation-magic suppression {suppressed}; other recipients and source-specific records are unchanged. Expiration clocks and already spent actions remain. Extraordinary adaptations are unaffected."
            )],
        )
    }

    pub fn activate_draconic_adaptation(
        &self,
        d: &CharacterDraft,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> EngineResult<PlayResult> {
        self.activate_draconic_adaptation_with_sharing(
            d,
            defensive_die,
            threats_resolved,
            injuries,
            &BTreeSet::new(),
        )
    }

    pub fn activate_draconic_adaptation_with_sharing(
        &self,
        d: &CharacterDraft,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        recipients: &BTreeSet<String>,
    ) -> EngineResult<PlayResult> {
        self.activate_draconic_adaptation_with_context(
            d,
            defensive_die,
            threats_resolved,
            injuries,
            recipients,
            &[],
        )
    }

    pub fn activate_draconic_adaptation_with_context(
        &self,
        d: &CharacterDraft,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        recipients: &BTreeSet<String>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let adaptation = crate::dragon_aura::adaptation(self.pack(), d)
            .ok_or_else(|| EngineError::rule_failure("Acquire a compatible Draconic Adaptation"))?;
        let (spell, spell_level) = match adaptation {
            DraconicAdaptation::EndureElements => ("Endure Elements", 1u32),
            DraconicAdaptation::SpiderClimb => ("Spider Climb", 2),
            _ => {
                return Err(EngineError::not_implemented(
                    "This activation currently implements brass Endure Elements and copper Spider Climb only",
                ));
            }
        };
        if magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
            || crate::combat::condition(&d.class_play, "self", "fascinated")
        {
            return Err(EngineError::rule_failure(
                "Spell-like adaptation requires unsuppressed magic and the ability to concentrate",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, "self", "unconscious")
        {
            return Err(EngineError::rule_failure(
                "A conscious Dragon Shaman is required",
            ));
        }
        if !recipients.is_empty() && d.level_in_class("Dragon Shaman") < 13
            || recipients.len() > 100
        {
            return Err(EngineError::rule_failure(
                "Adaptation sharing requires Dragon Shaman 13+ and at most 100 recipients",
            ));
        }
        validate_adaptation_sharing_recipients_checked(
            &d.class_play,
            actor,
            recipients,
            false,
            "Register every sharing recipient",
            "Share only with separate living allies within 30 feet at activation",
        )?;
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::rule_failure(
                "Resolve ordinary activation provocation or supply a defensive Concentration roll",
            ));
        }
        let (cl, dc, _) = draconic_sla_cl_and_dc_checked(self, d, spell_level)?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let passed = resolve_draconic_sla_checks_checked(
            self,
            d,
            &mut state,
            &DraconicSlaTiming {
                spell_level,
                defensive_die,
                defensive_event: format!("adaptation-defensive:{}", d.class_play.revision),
                defensive_source: format!("Actual defensive {spell} adaptation activation"),
                injuries,
                environment,
                immediate_action: false,
                has_recipients: !recipients.is_empty(),
                discharge_reason: "A Draconic Adaptation spell-like ability was activated",
            },
            Some(format!(
                "{spell} adaptation: standard action, self only, CL {cl}, DC {dc}. At will; no spell slot, component, focus, XP cost or armor spell-failure roll. Defensive Concentration passed {{passed}}."
            )),
            &mut facts,
        )?;
        if !recipients.is_empty() {
            facts.push(
                "Sharing selected at activation; one swift action also spent, including an executed Concentration failure."
                    .into(),
            );
        }
        let castings = if passed {
            self.record_self_and_shared_adaptation_checked(
                d,
                &mut state,
                RecordedAdaptationSpec {
                    adaptation,
                    spell,
                    cl,
                    dc,
                    recipients,
                },
                &mut facts,
            )?
        } else {
            Vec::new()
        };
        state.draconic.draconic_adaptation_activations.push(
            pcgen_core::dragon_aura::DraconicAdaptationActivation {
                adaptation,
                seconds: state.scene.encounter.seconds,
                class_level: d.level_in_class("Dragon Shaman"),
                caster_level: cl,
                save_dc: dc,
                defensive_die,
                threats_resolved,
                injuries: injuries.to_vec(),
                environment: environment.to_vec(),
                recipients: recipients.clone(),
                immediate_action_spent: false,
                standard_action_spent: true,
                swift_action_spent: !recipients.is_empty(),
                passed,
                castings,
                facts: facts.clone(),
            },
        );
        finish_checked(state, passed, facts)
    }

    /// PHB II p.13 and the equivalent Feather Fall spell; actual free fall only.
    pub fn activate_draconic_feather_fall(
        &self,
        d: &CharacterDraft,
        request: DraconicFeatherFallRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let DraconicFeatherFallRequest {
            free_fall_confirmed,
            load_confirmed,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
        } = request;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        if crate::dragon_aura::adaptation(self.pack(), d) != Some(DraconicAdaptation::FeatherFall)
            || magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
            || !free_fall_confirmed
            || !load_confirmed
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed silver adaptation, actual free fall, concentration capability and gear within maximum load",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || ["unconscious", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || crate::spirit_form::incorporeal(&d.class_play, "self")
        {
            return Err(EngineError::rule_failure(
                "Require a conscious corporeal free-falling shaman",
            ));
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::rule_failure(
                "Resolve SLA provocation or supply actual defensive Concentration",
            ));
        }
        let (cl, dc, snapshot) = draconic_sla_cl_and_dc_checked(self, d, 1)?;
        let equivalents = 1u64
            .checked_shl(
                u32::try_from(snapshot.size_rank.saturating_sub(4))
                    .map_err(|_| EngineError::overflow("Size overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Size capacity overflow"))?;
        if equivalents
            > u64::try_from(cl).map_err(|_| EngineError::rule_failure("Negative caster level"))?
        {
            return Err(EngineError::rule_failure(
                "Current size exceeds Feather Fall's Medium-equivalent target capacity at this caster level",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let passed = resolve_draconic_sla_checks_checked(
            self,
            d,
            &mut state,
            &DraconicSlaTiming {
                spell_level: 1,
                defensive_die,
                defensive_event: format!("feather-fall-defensive:{}", d.class_play.revision),
                defensive_source: "Actual defensive Feather Fall adaptation".into(),
                injuries,
                environment,
                immediate_action: true,
                has_recipients: false,
                discharge_reason: "Feather Fall adaptation activated",
            },
            None,
            &mut facts,
        )?;
        let mut castings = Vec::new();
        if passed {
            let casting = record_draconic_sla_base_casting_checked(
                self,
                d,
                &mut state,
                "Feather Fall",
                cl,
                dc,
                "Feather Fall casting unavailable",
            )?;
            let cast = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or_else(|| EngineError::rule_failure("Feather Fall casting unavailable"))?;
            cast.bound_target = Some("self".into());
            cast.defense = None;
            cast.impact = None;
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(
                    u64::try_from(cl)
                        .map_err(|_| EngineError::rule_failure("Negative caster level"))?
                        .checked_mul(6)
                        .ok_or_else(|| EngineError::overflow("Duration overflow"))?,
                )
                .ok_or_else(|| EngineError::overflow("Duration overflow"))?;
            state.draconic.draconic_adaptation_effects.insert(
                casting.clone(),
                DraconicAdaptationEffect {
                    adaptation: DraconicAdaptation::FeatherFall,
                    expires,
                    target: "self".into(),
                    shared_from: None,
                    sharing_rescinded: false,
                },
            );
            castings.push(casting);
            facts.push(format!(
                "Feather Fall self effect: CL {cl}, expires at second {expires} or landing. Descent 60 feet per round; no landing damage while active. Advance actual descent time separately; flight, attacks and charges are not free fall."
            ));
        }
        facts.push(format!(
            "At-will Feather Fall adaptation: immediate action spent, success {passed}; no standard action, slot, components, focus, XP or ASF. Actual free fall and maximum-load eligibility confirmed. Immediate-action debt remains even on executed disruption. Sharing is not implemented by this operation."
        ));
        state.draconic.draconic_adaptation_activations.push(
            pcgen_core::dragon_aura::DraconicAdaptationActivation {
                adaptation: DraconicAdaptation::FeatherFall,
                seconds: state.scene.encounter.seconds,
                class_level: d.level_in_class("Dragon Shaman"),
                caster_level: cl,
                save_dc: dc,
                defensive_die,
                threats_resolved,
                injuries: injuries.to_vec(),
                environment: environment.to_vec(),
                recipients: Default::default(),
                immediate_action_spent: true,
                standard_action_spent: false,
                swift_action_spent: false,
                passed,
                castings,
                facts: facts.clone(),
            },
        );
        finish_checked(state, passed, facts)
    }

    pub fn draconic_endure_elements_protects(
        &self,
        d: &CharacterDraft,
        temperature_fahrenheit: i32,
    ) -> bool {
        (-50..=140).contains(&temperature_fahrenheit)
            && active(d, DraconicAdaptation::EndureElements)
    }

    pub fn draconic_endure_elements_protects_target(
        &self,
        d: &CharacterDraft,
        target: &str,
        temperature_fahrenheit: i32,
    ) -> bool {
        (-50..=140).contains(&temperature_fahrenheit)
            && active_for(d, target, DraconicAdaptation::EndureElements)
    }

    pub fn draconic_spider_climb_speed(&self, d: &CharacterDraft, target: &str) -> u32 {
        if active_for(d, target, DraconicAdaptation::SpiderClimb) {
            20
        } else {
            0
        }
    }
}
