//! PHB II p.13: self-only brass/copper spell-like adaptation transactions.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::dragon_aura::{DraconicAdaptation, DraconicAdaptationEffect};
pub(crate) fn active(d: &CharacterDraft, adaptation: DraconicAdaptation) -> bool {
    active_for(d, "self", adaptation)
}
pub(crate) fn active_for(d: &CharacterDraft, target: &str, adaptation: DraconicAdaptation) -> bool {
    !magic_suppressed(&d.class_play, target)
        && d.class_play
            .draconic
            .draconic_adaptation_effects
            .iter()
            .any(|(casting, effect)| {
                effect.target == target
                    && effect.adaptation == adaptation
                    && ongoing(&d.class_play, casting, effect)
            })
}
pub(crate) fn magic_suppressed(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
    target == "self" && state.draconic.draconic_adaptation_magic_suppressed
        || state
            .draconic
            .draconic_adaptation_suppression_sources
            .get(target)
            .is_some_and(|sources| !sources.is_empty())
}
pub(crate) fn ongoing(
    state: &pcgen_core::class_play::ClassPlay,
    casting: &str,
    effect: &DraconicAdaptationEffect,
) -> bool {
    !effect.sharing_rescinded
        && effect.expires > state.scene.encounter.seconds
        && state.scene.cast_effects.get(casting).is_some_and(|cast| {
            !cast.ended
                && (effect.shared_from.is_none()
                    || effect.adaptation == DraconicAdaptation::Ventriloquism
                    || cast
                        .resolved
                        .values()
                        .any(|outcome| outcome.effect == "full" && !outcome.resisted))
        })
        && effect.shared_from.as_ref().is_none_or(|parent| {
            state
                .scene
                .cast_effects
                .get(parent)
                .is_some_and(|cast| !cast.ended)
                && state
                    .draconic
                    .draconic_adaptation_effects
                    .get(parent)
                    .is_some_and(|source| {
                        !source.sharing_rescinded && source.expires > state.scene.encounter.seconds
                    })
        })
}
pub(crate) fn dispel_candidates(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> Vec<(i32, String)> {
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
pub(crate) fn end_delivery(
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    target: &str,
) {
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
pub(crate) fn end_feather_fall_on_landing(state: &mut pcgen_core::class_play::ClassPlay) {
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
pub(crate) fn require_descent_clock(
    state: &pcgen_core::class_play::ClassPlay,
    next: u64,
) -> Result<(), String> {
    if state
        .draconic
        .draconic_feather_descents
        .iter()
        .any(|descent| descent.ended.is_none() && next > descent.settled_at)
    {
        return Err("Advance the active Feather Fall descent explicitly, or record its actual interruption before advancing the general clock".into());
    }
    Ok(())
}
impl Engine {
    pub fn begin_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        casting: &str,
        height_feet: u32,
    ) -> Result<PlayResult, String> {
        if height_feet == 0
            || d.class_play
                .draconic
                .draconic_feather_descents
                .iter()
                .any(|descent| descent.ended.is_none() || descent.casting == casting)
        {
            return Err("Record a positive remaining fall height, with no open descent and no replay of this casting's descent".into());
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
            .ok_or("Select the actual self Feather Fall casting")?;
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
            return Err("Begin descent at the successful unsuppressed activation's actual time; older unrecorded travel cannot be reconstructed".into());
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
        crate::feature_resolution::finish(state,true,vec![format!("Feather Fall descent begun from actual remaining height {height_feet} feet, source {casting}; no additional action or activation. General clock advancement now requires explicit descent settlement.")])
    }
    pub fn interrupt_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Identify the actual descent interruption, suppression, collision or change of movement".into());
        }
        let mut state = d.class_play.clone();
        let descent = state
            .draconic
            .draconic_feather_descents
            .iter_mut()
            .find(|descent| descent.ended.is_none())
            .ok_or("No active Feather Fall descent")?;
        if descent.settled_at != state.scene.encounter.seconds {
            return Err("Settle elapsed descent before recording an interruption".into());
        }
        let remaining = descent.remaining_feet;
        descent.ended = Some(source.trim().into());
        crate::feature_resolution::finish(state,true,vec![format!("Feather Fall trajectory interrupted: {source}; actual remaining height {remaining} feet retained. No landing, falling damage or elapsed travel was invented. The spell's separate suppression/expiration remains; resolve residual normal falling or changed movement separately.")])
    }
    pub fn advance_draconic_feather_descent(
        &self,
        d: &CharacterDraft,
        seconds: u32,
    ) -> Result<PlayResult, String> {
        if seconds == 0 {
            return Err("Descent advancement requires positive actual elapsed seconds".into());
        }
        let index = d
            .class_play
            .draconic
            .draconic_feather_descents
            .iter()
            .position(|descent| descent.ended.is_none())
            .ok_or("Begin the actual Feather Fall descent first")?;
        let descent = &d.class_play.draconic.draconic_feather_descents[index];
        let effect = d
            .class_play
            .draconic
            .draconic_adaptation_effects
            .get(&descent.casting)
            .ok_or("Original Feather Fall effect unavailable")?;
        if descent.settled_at != d.class_play.scene.encounter.seconds
            || !ongoing(&d.class_play, &descent.casting, effect)
            || magic_suppressed(&d.class_play, "self")
        {
            return Err("The original descent source is no longer active; record its actual interruption and resolve remaining movement separately".into());
        }
        let next = descent
            .settled_at
            .checked_add(u64::from(seconds))
            .ok_or("Descent clock overflow")?;
        let landing_seconds = u64::from(descent.remaining_feet)
            .checked_add(9)
            .ok_or("Landing interval overflow")?
            / 10;
        if u64::from(seconds) > landing_seconds || next > effect.expires {
            return Err(
                "Advance no farther than the next landing or original expiration boundary".into(),
            );
        }
        let distance = u64::from(seconds)
            .checked_mul(10)
            .ok_or("Descent distance overflow")?;
        let landed = distance >= u64::from(descent.remaining_feet);
        if landed && next == effect.expires {
            return Err("Landing coincides with expiration; record the table's actual simultaneous-event ordering outside this trajectory path".into());
        }
        // Only this operation temporarily releases the generic clock guard. It
        // restores the original history before returning any state to commit.
        let mut shadow = d.clone();
        shadow.class_play.draconic.draconic_feather_descents[index].ended =
            Some("Internal descent clock advancement".into());
        let mut result = self.advance_ability_time(&shadow, seconds)?;
        let mut settled = descent.clone();
        settled.settled_at = next;
        settled.remaining_feet = settled.remaining_feet.saturating_sub(
            u32::try_from(distance.min(u64::from(settled.remaining_feet)))
                .map_err(|_| "Descent distance overflow")?,
        );
        if landed {
            settled.ended = Some("Landed under Feather Fall".into());
            end_feather_fall_on_landing(&mut result.state);
        } else if next == effect.expires {
            settled.ended = Some("Original Feather Fall duration expired before landing".into());
        }
        result.state.draconic.draconic_feather_descents[index] = settled.clone();
        result.facts.push(format!("Feather Fall source {}: advanced {seconds} seconds at 10 feet/second (60 feet/round), remaining height {} feet; landed {landed}. Protected landing takes no damage and ends self sources. If expired in midair, resolve a normal fall from the remaining height; no new activation or action was charged.",descent.casting,settled.remaining_feet));
        Ok(result)
    }
    pub fn require_draconic_adaptation_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.draconic.draconic_feather_descents
            != after.class_play.draconic.draconic_feather_descents
        {
            return Err("Use actual Feather Fall descent operations instead of rewriting elapsed travel and landing evidence".into());
        }
        if before.class_play.draconic.draconic_adaptation_activations
            != after.class_play.draconic.draconic_adaptation_activations
        {
            return Err("Use actual Draconic Adaptation activation operations instead of rewriting committed attempt history".into());
        }
        Ok(())
    }
    pub fn record_draconic_adaptation_suppression_source(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Select a registered recipient and identify the actual magic-suppression source"
                    .into(),
            );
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
                .ok_or("This recipient has no source-specific suppression record")?;
            if !sources.remove(source) {
                return Err("No matching suppression source on this recipient".into());
            }
            if sources.is_empty() {
                state
                    .draconic
                    .draconic_adaptation_suppression_sources
                    .remove(target);
            }
        }
        let blocked = magic_suppressed(&state, target);
        crate::feature_resolution::finish(state,true,vec![format!("Adaptation suppression source {source} on {target}: present {suppressed}, magic currently suppressed {blocked}. Other recipients and suppression sources remain independent. Original expiration, prior expenditure and dispel endings remain; extraordinary adaptations are unaffected. Area geometry and source arrival/departure were adjudicated externally.")])
    }
    pub fn traverse_spider_climb(
        &self,
        d: &CharacterDraft,
        source: pcgen_core::movement::SpiderClimbSource,
        surface: pcgen_core::movement::SpiderClimbSurface,
        distance_feet: u32,
        both_hands_free: bool,
        running: bool,
        movement_interruptions_resolved: bool,
    ) -> Result<PlayResult, String> {
        use pcgen_core::movement::{SpiderClimbSource, SpiderClimbTraversal};
        crate::five_foot_step::require_no_step(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let source_active = match source {
            SpiderClimbSource::DraconicAdaptation => active(d, DraconicAdaptation::SpiderClimb),
            SpiderClimbSource::WarlockSpiderwalk => {
                crate::warlock_skill_invocations::active(d, "Spiderwalk")
            }
        };
        if !source_active || !both_hands_free || running || !movement_interruptions_resolved {
            return Err("Spider Climb traversal requires its active source, both hands free, no running and resolved movement interruptions/opportunities".into());
        }
        let effective = self.scout_freedom_context(d);
        let context = effective.as_ref().unwrap_or(d);
        let actor = context
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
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
            return Err("This actor cannot physically traverse the surface".into());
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
            return Err(
                "Confused movement needs its dedicated behavior and route resolution".into(),
            );
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Begin the actual own turn before climbing")?
            .turn;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let speed = snapshot.movement.get("climb").copied().unwrap_or(0).min(20);
        if distance_feet == 0 || distance_feet > speed {
            return Err("One Spider Climb move cannot exceed the source's current climb speed, at most 20 feet".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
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
        crate::feature_resolution::finish(state,true,vec![format!("{source:?}: traversed {distance_feet} feet along {surface:?}, one actual move action, no Climb check required. Both hands remain free; no running. Retains Dexterity to AC and grants opponents no special climbing attack bonus. This records traversed progress; update scene position/elevation separately. Independent hazards and interruptions are not negated.")])
    }
    pub fn record_draconic_adaptation_magic_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.draconic.draconic_adaptation_magic_suppressed = suppressed;
        crate::feature_resolution::finish(state,true,vec![format!("Legacy self adaptation-magic suppression {suppressed}; other recipients and source-specific records are unchanged. Expiration clocks and already spent actions remain. Extraordinary adaptations are unaffected.")])
    }
    pub fn activate_draconic_adaptation(
        &self,
        d: &CharacterDraft,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> Result<PlayResult, String> {
        self.activate_draconic_adaptation_with_sharing(
            d,
            defensive_die,
            threats_resolved,
            injuries,
            &std::collections::BTreeSet::new(),
        )
    }
    pub fn activate_draconic_adaptation_with_sharing(
        &self,
        d: &CharacterDraft,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        recipients: &std::collections::BTreeSet<String>,
    ) -> Result<PlayResult, String> {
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
        recipients: &std::collections::BTreeSet<String>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        let adaptation = crate::dragon_aura::adaptation(self.pack(), d)
            .ok_or("Acquire a compatible Draconic Adaptation")?;
        let (spell,spell_level)=match adaptation {DraconicAdaptation::EndureElements=>("Endure Elements",1u32),DraconicAdaptation::SpiderClimb=>("Spider Climb",2),_=>return Err("This activation currently implements brass Endure Elements and copper Spider Climb only".into())};
        if magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
            || crate::combat::condition(&d.class_play, "self", "fascinated")
        {
            return Err(
                "Spell-like adaptation requires unsuppressed magic and the ability to concentrate"
                    .into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, "self", "unconscious")
        {
            return Err("A conscious Dragon Shaman is required".into());
        }
        if !recipients.is_empty() && d.level_in_class("Dragon Shaman") < 13
            || recipients.len() > 100
        {
            return Err(
                "Adaptation sharing requires Dragon Shaman 13+ and at most 100 recipients".into(),
            );
        }
        for target in recipients {
            let ally = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register every sharing recipient")?;
            if target == "self"
                || ally.dead
                || !ally.allied
                || crate::targeting::distance(actor, ally) > 30
            {
                return Err(
                    "Share only with separate living allies within 30 feet at activation".into(),
                );
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(
                "Resolve ordinary activation provocation or supply a defensive Concentration roll"
                    .into(),
            );
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let cl = crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(d.level_in_class("Dragon Shaman"))
                .map_err(|_| "Caster level overflow")?,
        )?;
        let dc = 10
            + spell_level as i32
            + (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                die,
                &format!("adaptation-defensive:{}", d.class_play.revision),
                &format!("Actual defensive {spell} adaptation activation"),
                true,
                &mut facts,
            )? >= 15 + i64::from(spell_level)
        } else {
            true
        };
        facts.push(format!("{spell} adaptation: standard action, self only, CL {cl}, DC {dc}. At will; no spell slot, component, focus, XP cost or armor spell-failure roll. Defensive Concentration passed {passed}."));
        passed &=
            self.resolve_sla_activation_injuries(d, &mut state, spell_level, injuries, &mut facts)?;
        passed &= self.resolve_sla_environment_checks(
            d,
            &mut state,
            spell_level,
            environment,
            &mut facts,
        )?;
        crate::reactive_actions::spend_standard_action(&mut state)?;
        passed &=
            self.resolve_grappled_casting_check(d, &mut state, i64::from(spell_level), &mut facts)?;
        if !recipients.is_empty() {
            crate::reactive_actions::spend_swift(&mut state)?;
            facts.push("Sharing selected at activation; one swift action also spent, including an executed Concentration failure.".into());
        }
        crate::touch_charges::discharge(
            &mut state,
            "A Draconic Adaptation spell-like ability was activated",
        );
        crate::concentration::end_detection_concentration(&mut state);
        let mut castings = Vec::new();
        if passed {
            let casting =
                self.record_spell_effect(d, &mut state, spell, cl, dc, None, false, &[])?;
            castings.push(casting.clone());
            let event = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("Adaptation casting unavailable")?;
            event.origin = pcgen_core::class_play::EffectOrigin::SpellLike {
                actor_id: "self".into(),
                creature_type: self.magical_creature_type(d, "self")?,
            };
            event.source_class = Some("Dragon Shaman".into());
            event.bound_target = Some("self".into());
            event.requires_touch = false;
            event.defense = Some(pcgen_core::magic::SpellDefenseRule {
                save: pcgen_core::magic::SaveKind::Will,
                on_save: pcgen_core::magic::SaveEffect::Negates,
                harmless: true,
                spell_resistance: true,
            });
            let duration = if adaptation == DraconicAdaptation::EndureElements {
                86400
            } else {
                u64::try_from(cl)
                    .map_err(|_| "Negative caster level")?
                    .checked_mul(600)
                    .ok_or("Duration overflow")?
            };
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(duration)
                .ok_or("Duration overflow")?;
            state.draconic.draconic_adaptation_effects.insert(
                casting.clone(),
                DraconicAdaptationEffect {
                    adaptation,
                    expires,
                    target: "self".into(),
                    shared_from: None,
                    sharing_rescinded: false,
                },
            );
            for (index, target) in recipients.iter().enumerate() {
                let shared_key = format!("{casting}:adaptation-share:{index}");
                let mut shared = state
                    .scene
                    .cast_effects
                    .get(&casting)
                    .ok_or("Original adaptation casting unavailable")?
                    .clone();
                shared.bound_target = Some(target.clone());
                shared.resolved.clear();
                shared.sr_results.clear();
                state.scene.cast_effects.insert(shared_key.clone(), shared);
                castings.push(shared_key.clone());
                state.scene.casting_planes.insert(
                    shared_key.clone(),
                    crate::monk_actions::actor_plane(&state, "self"),
                );
                state.draconic.draconic_adaptation_effects.insert(
                    shared_key.clone(),
                    DraconicAdaptationEffect {
                        adaptation,
                        expires,
                        target: target.clone(),
                        shared_from: Some(casting.clone()),
                        sharing_rescinded: false,
                    },
                );
                facts.push(format!("Sharing recipient {target}: {shared_key}; same CL/DC/expiry, defenses pending. Resolve harmless Will/SR normally before benefit; no additional action or spell resource."));
            }
            facts.push(format!("Self adaptation recorded as {casting}, expires at second {expires}. Dispel ends this source; suppression does not stop its clock. Repeated effects do not add climb speed or temperature protection."));
        }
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
        crate::feature_resolution::finish(state, passed, facts)
    }
    /// PHB II p.13 and the equivalent Feather Fall spell; actual free fall only.
    pub fn activate_draconic_feather_fall(
        &self,
        d: &CharacterDraft,
        free_fall_confirmed: bool,
        load_confirmed: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        if crate::dragon_aura::adaptation(self.pack(), d) != Some(DraconicAdaptation::FeatherFall)
            || magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
            || !free_fall_confirmed
            || !load_confirmed
        {
            return Err("Require unsuppressed silver adaptation, actual free fall, concentration capability and gear within maximum load".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || ["unconscious", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || crate::spirit_form::incorporeal(&d.class_play, "self")
        {
            return Err("Require a conscious corporeal free-falling shaman".into());
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err("Resolve SLA provocation or supply actual defensive Concentration".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let cl = crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(d.level_in_class("Dragon Shaman"))
                .map_err(|_| "Caster level overflow")?,
        )?;
        let equivalents = 1u64
            .checked_shl(
                u32::try_from(snapshot.size_rank.saturating_sub(4)).map_err(|_| "Size overflow")?,
            )
            .ok_or("Size capacity overflow")?;
        if equivalents > u64::try_from(cl).map_err(|_| "Negative caster level")? {
            return Err("Current size exceeds Feather Fall's Medium-equivalent target capacity at this caster level".into());
        }
        let dc =
            11 + (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                die,
                &format!("feather-fall-defensive:{}", d.class_play.revision),
                "Actual defensive Feather Fall adaptation",
                true,
                &mut facts,
            )? >= 16
        } else {
            true
        };
        passed &= self.resolve_sla_activation_injuries(d, &mut state, 1, injuries, &mut facts)?;
        passed &= self.resolve_sla_environment_checks(d, &mut state, 1, environment, &mut facts)?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, 1, &mut facts)?;
        crate::reactive_actions::spend_immediate(&mut state)?;
        crate::touch_charges::discharge(&mut state, "Feather Fall adaptation activated");
        crate::concentration::end_detection_concentration(&mut state);
        let mut castings = Vec::new();
        if passed {
            let casting =
                self.record_spell_effect(d, &mut state, "Feather Fall", cl, dc, None, false, &[])?;
            let cast = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("Feather Fall casting unavailable")?;
            cast.origin = pcgen_core::class_play::EffectOrigin::SpellLike {
                actor_id: "self".into(),
                creature_type: self.magical_creature_type(d, "self")?,
            };
            cast.source_class = Some("Dragon Shaman".into());
            cast.bound_target = Some("self".into());
            cast.requires_touch = false;
            cast.defense = None;
            cast.impact = None;
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(
                    u64::try_from(cl)
                        .map_err(|_| "Negative caster level")?
                        .checked_mul(6)
                        .ok_or("Duration overflow")?,
                )
                .ok_or("Duration overflow")?;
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
            facts.push(format!("Feather Fall self effect: CL {cl}, expires at second {expires} or landing. Descent 60 feet per round; no landing damage while active. Advance actual descent time separately; flight, attacks and charges are not free fall."));
        }
        facts.push(format!("At-will Feather Fall adaptation: immediate action spent, success {passed}; no standard action, slot, components, focus, XP or ASF. Actual free fall and maximum-load eligibility confirmed. Immediate-action debt remains even on executed disruption. Sharing is not implemented by this operation."));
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
        crate::feature_resolution::finish(state, passed, facts)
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
