//! PHB II p.13 / SRD Ventriloquism: source-bound figment and listener disbelief.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::dragon_aura::{DraconicAdaptation, VentriloquismProjection};

#[derive(Debug, Clone, Copy, Default)]
pub struct DraconicVentriloquismActivation<'a> {
    pub x: i32,
    pub y: i32,
    pub line_of_effect: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    pub recipients: Option<&'a std::collections::BTreeSet<String>>,
}

#[derive(Debug, Clone)]
pub struct DraconicVentriloquismEmission<'a> {
    pub key: &'a str,
    pub sound: &'a str,
    pub language: Option<&'a str>,
    pub normally_vocalizable: bool,
    pub heard: std::collections::BTreeSet<String>,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct VentriloquismProjectionSpec<'a> {
    x: i32,
    y: i32,
    cl: i32,
    dc: i32,
    recipients: &'a std::collections::BTreeSet<String>,
}
fn projection<'a>(d: &'a CharacterDraft, key: &str) -> Result<&'a VentriloquismProjection, String> {
    if let Some(delivery) = d.class_play.draconic.draconic_adaptation_effects.get(key) {
        if delivery.sharing_rescinded
            || delivery.shared_from.as_ref().is_some_and(|parent| {
                d.class_play
                    .scene
                    .cast_effects
                    .get(parent)
                    .is_none_or(|cast| cast.ended)
            })
        {
            return Err("The original projection or its sharing has ended".into());
        }
    }
    d.class_play
        .draconic
        .draconic_ventriloquism
        .get(key)
        .filter(|effect| {
            effect.expires > d.class_play.scene.encounter.seconds
                && !effect.suppressed
                && effect.suppression_sources.is_empty()
                && d.class_play
                    .scene
                    .cast_effects
                    .get(key)
                    .is_some_and(|cast| !cast.ended)
        })
        .ok_or_else(|| "Select an active, unsuppressed Ventriloquism source".into())
}
fn evidence_projection<'a>(
    d: &'a CharacterDraft,
    key: &str,
) -> Result<&'a VentriloquismProjection, String> {
    if let Some(delivery) = d.class_play.draconic.draconic_adaptation_effects.get(key) {
        if delivery.sharing_rescinded
            || delivery.shared_from.as_ref().is_some_and(|parent| {
                d.class_play
                    .scene
                    .cast_effects
                    .get(parent)
                    .is_none_or(|cast| cast.ended)
            })
        {
            return Err("The original projection or its sharing has ended".into());
        }
    }
    d.class_play
        .draconic
        .draconic_ventriloquism
        .get(key)
        .filter(|effect| {
            effect.expires > d.class_play.scene.encounter.seconds
                && d.class_play
                    .scene
                    .cast_effects
                    .get(key)
                    .is_some_and(|cast| !cast.ended)
        })
        .ok_or_else(|| "Select an unexpired, unended projection known to the participants".into())
}
impl Engine {
    pub fn dispel_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        projection_id: &str,
        dispel_id: &str,
        die: Option<u32>,
        legal_effect_path: bool,
    ) -> Result<PlayResult, String> {
        let effect = evidence_projection(d, projection_id)?;
        if !legal_effect_path {
            return Err("Resolve line of effect and any suppression interaction at the projected effect before targeted dispel".into());
        }
        let original = d
            .class_play
            .scene
            .cast_effects
            .get(projection_id)
            .ok_or("Projection source unavailable")?;
        let dispel = d
            .class_play
            .scene
            .cast_effects
            .get(dispel_id)
            .ok_or("Cast and record Dispel Magic before resolving its target")?;
        if dispel.ended
            || dispel.round >= dispel.rounds
            || !dispel.resolved.is_empty()
            || dispel.requires_touch
            || dispel.native_ranged_attack_required
        {
            return Err("Select an unused completed non-touch Dispel Magic delivery".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&dispel.spell)
                    || spell.id.eq_ignore_ascii_case(&dispel.spell)
            })
            .ok_or("Dispel spell definition unavailable")?;
        if !matches!(
            definition.name.to_ascii_lowercase().as_str(),
            "dispel magic"
                | "greater dispel magic"
                | "dispel magic, greater"
                | "dispel magic (greater)"
        ) {
            return Err(
                "This point-targeted path supports Dispel Magic and Greater Dispel Magic".into(),
            );
        }
        let maximum = match &dispel.impact {
            Some(pcgen_core::combat::TouchImpact::Dispel { maximum_bonus }) => {
                i32::try_from(*maximum_bonus).map_err(|_| "Dispel bonus cap overflow")?
            }
            _ => return Err("Structured dispel impact required".into()),
        };
        let caster = |cast: &pcgen_core::class_play::CastEffect| {
            cast.caster_actor
                .clone()
                .unwrap_or_else(|| match &cast.origin {
                    pcgen_core::class_play::EffectOrigin::Spell => "self".into(),
                    pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => {
                        actor_id.clone()
                    }
                })
        };
        let actor_id = caster(dispel);
        let actor = d
            .class_play
            .scene
            .actors
            .get(&actor_id)
            .ok_or("Register the dispeller's source actor")?;
        let source_plane = d
            .class_play
            .scene
            .casting_planes
            .get(dispel_id)
            .copied()
            .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, &actor_id));
        let effect_plane = d
            .class_play
            .scene
            .casting_planes
            .get(projection_id)
            .copied()
            .unwrap_or_else(|| crate::monk_actions::actor_plane(&d.class_play, "self"));
        if !self.spell_reaches_between_planes(source_plane, effect_plane, &dispel.spell)? {
            return Err("The dispel cannot reach the projected effect across these planes".into());
        }
        let multiplier = if dispel
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Enlarge)
        {
            2
        } else {
            1
        };
        let range = crate::targeting::range_feet(
            definition.profile.range,
            dispel.caster_level,
            multiplier,
            definition.profile.fixed_range_feet,
        )?
        .ok_or("Dispel range unavailable")?;
        let mut point = actor.clone();
        point.x = effect.x;
        point.y = effect.y;
        point.space = 1;
        if crate::targeting::distance(actor, &point) > range {
            return Err("Projected effect is outside this dispel's range".into());
        }
        let own = actor_id == caster(original);
        let dc = 11i64 + i64::from(original.caster_level);
        let passed = if own {
            true
        } else {
            let die = die
                .filter(|die| (1..=20).contains(die))
                .ok_or("Supply the dispel-check d20")?;
            i64::from(die) + i64::from(dispel.caster_level.min(maximum)) >= dc
        };
        let mut state = d.class_play.clone();
        if passed {
            state
                .scene
                .cast_effects
                .get_mut(projection_id)
                .ok_or("Projection source disappeared")?
                .ended = true;
        }
        let facts=vec![format!("Targeted dispel {dispel_id} against projection {projection_id} at ({},{}): source caster {actor_id}, original-caster automatic success {own}, check {:?} + capped CL {} against DC {dc}, success {passed}. Natural 1/20 do not determine a dispel check. Existing casting delivery consumed once; no second action, slot, component or SR/save. Projection history retained.",effect.x,effect.y,die,dispel.caster_level.min(maximum))];
        let delivery = state
            .scene
            .cast_effects
            .get_mut(dispel_id)
            .ok_or("Dispel source disappeared")?;
        delivery.ended = true;
        delivery.resolved.insert(
            format!("projection:{projection_id}"),
            pcgen_core::class_play::DefenseOutcome {
                resisted: false,
                saved: None,
                damage: None,
                effect: if passed {
                    "dispelled".into()
                } else {
                    "dispel_failed".into()
                },
                facts: facts.clone(),
            },
        );
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn activate_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        line_of_effect: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
    ) -> Result<PlayResult, String> {
        self.activate_draconic_ventriloquism_with_injuries(
            d,
            DraconicVentriloquismActivation {
                x,
                y,
                line_of_effect,
                defensive_die,
                threats_resolved,
                ..Default::default()
            },
        )
    }
    pub fn activate_draconic_ventriloquism_with_injuries(
        &self,
        d: &CharacterDraft,
        request: DraconicVentriloquismActivation<'_>,
    ) -> Result<PlayResult, String> {
        self.activate_draconic_ventriloquism_with_context(
            d,
            DraconicVentriloquismActivation {
                environment: &[],
                recipients: None,
                ..request
            },
        )
    }
    pub fn activate_draconic_ventriloquism_with_context(
        &self,
        d: &CharacterDraft,
        request: DraconicVentriloquismActivation<'_>,
    ) -> Result<PlayResult, String> {
        self.activate_draconic_ventriloquism_with_sharing(
            d,
            DraconicVentriloquismActivation {
                recipients: None,
                ..request
            },
        )
    }
    pub fn activate_draconic_ventriloquism_with_sharing(
        &self,
        d: &CharacterDraft,
        request: DraconicVentriloquismActivation<'_>,
    ) -> Result<PlayResult, String> {
        let DraconicVentriloquismActivation {
            x,
            y,
            line_of_effect,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
            recipients,
        } = request;
        let empty_recipients = std::collections::BTreeSet::new();
        let recipients = recipients.unwrap_or(&empty_recipients);
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        if crate::dragon_aura::adaptation(self.pack(), d) != Some(DraconicAdaptation::Ventriloquism)
            || crate::dragon_adaptation::magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(
                "Require unsuppressed blue Draconic Adaptation and concentration capability".into(),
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
            || ["unconscious", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("A conscious, capable caster is required".into());
        }
        if recipients.len() > 100
            || !recipients.is_empty() && d.level_in_class("Dragon Shaman") < 13
        {
            return Err(
                "Ventriloquism sharing requires Dragon Shaman 13+ and at most 100 allies".into(),
            );
        }
        for target in recipients {
            let ally = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register every adaptation recipient")?;
            if target == "self"
                || !ally.living()
                || !ally.allied
                || crate::targeting::distance(actor, ally) > 30
            {
                return Err("Select separate living allies within 30 feet at activation".into());
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        if !line_of_effect || x.unsigned_abs() > 100000 || y.unsigned_abs() > 100000 {
            return Err("Confirm line of effect to a bounded sound-origin point".into());
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(
                "Resolve activation provocation/disruption or supply defensive Concentration"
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
        let mut point = actor.clone();
        point.x = x;
        point.y = y;
        point.space = 1;
        if u64::from(crate::targeting::distance(actor, &point))
            > 25 + 5 * (u64::try_from(cl).map_err(|_| "Negative CL")? / 2)
        {
            return Err("Ventriloquism's origin must be within close range at activation".into());
        }
        let dc =
            11 + (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        let mut state = d.class_play.clone();
        let mut injury_facts = Vec::new();
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("ventriloquism-defensive:{}", d.class_play.revision),
                    source: "Actual defensive Ventriloquism activation",
                    combat_casting: true,
                },
                &mut injury_facts,
            )? >= 16
        } else {
            true
        };
        passed &=
            self.resolve_sla_activation_injuries(d, &mut state, 1, injuries, &mut injury_facts)?;
        passed &=
            self.resolve_sla_environment_checks(d, &mut state, 1, environment, &mut injury_facts)?;
        crate::reactive_actions::spend_standard_action(&mut state)?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, 1, &mut injury_facts)?;
        if !recipients.is_empty() {
            crate::reactive_actions::spend_swift(&mut state)?;
        }
        crate::touch_charges::discharge(&mut state, "Ventriloquism SLA activated");
        crate::concentration::end_detection_concentration(&mut state);
        let mut facts=vec![format!("Ventriloquism adaptation: at-will standard-action attempt, CL {cl}, Will disbelief DC {dc}, Concentration success {passed}; no slot, focus, component, XP or ASF. Standard action spent even on an executed Concentration failure.")];
        facts.extend(injury_facts);
        let castings = if passed {
            self.record_ventriloquism_projections(
                d,
                &mut state,
                VentriloquismProjectionSpec {
                    x,
                    y,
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
                adaptation: DraconicAdaptation::Ventriloquism,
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
    fn record_ventriloquism_projections(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        spec: VentriloquismProjectionSpec<'_>,
        facts: &mut Vec<String>,
    ) -> Result<Vec<String>, String> {
        let VentriloquismProjectionSpec {
            x,
            y,
            cl,
            dc,
            recipients,
        } = spec;
        let mut castings = Vec::new();
        let key = self.record_spell_effect(
            d,
            state,
            crate::spell_defenses::recording::SpellEffectRecord {
                spell: "Ventriloquism",
                cl,
                dc,
                damage: None,
                use_feats: false,
                metamagic: &[],
            },
        )?;
        castings.push(key.clone());
        let cast = state
            .scene
            .cast_effects
            .get_mut(&key)
            .ok_or("Projection casting unavailable")?;
        cast.origin = pcgen_core::class_play::EffectOrigin::SpellLike {
            actor_id: "self".into(),
            creature_type: self.magical_creature_type(d, "self")?,
        };
        cast.source_class = Some("Dragon Shaman".into());
        cast.bound_target = None;
        cast.requires_touch = false;
        cast.defense = None;
        cast.impact = None;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(
                u64::try_from(cl)
                    .map_err(|_| "Negative CL")?
                    .checked_mul(60)
                    .ok_or("Duration overflow")?,
            )
            .ok_or("Duration overflow")?;
        state.draconic.draconic_ventriloquism.insert(
            key.clone(),
            VentriloquismProjection {
                x,
                y,
                expires,
                suppressed: false,
                suppression_sources: Default::default(),
                heard: Default::default(),
                disbelief: Default::default(),
                utterances: Vec::new(),
                proof_evidence: Vec::new(),
                warnings: Default::default(),
                warning_saves: Default::default(),
            },
        );
        state.draconic.draconic_adaptation_effects.insert(
            key.clone(),
            pcgen_core::dragon_aura::DraconicAdaptationEffect {
                adaptation: DraconicAdaptation::Ventriloquism,
                expires,
                target: "self".into(),
                shared_from: None,
                sharing_rescinded: false,
            },
        );
        for (index, target) in recipients.iter().enumerate() {
            let child = format!("{key}:adaptation-share:{index}");
            let shared = state
                .scene
                .cast_effects
                .get(&key)
                .ok_or("Original projection unavailable")?
                .clone();
            state.scene.cast_effects.insert(child.clone(), shared);
            let plane = crate::monk_actions::actor_plane(state, "self");
            state.scene.casting_planes.insert(child.clone(), plane);
            let projection = state
                .draconic
                .draconic_ventriloquism
                .get(&key)
                .ok_or("Original projection unavailable")?
                .clone();
            state
                .draconic
                .draconic_ventriloquism
                .insert(child.clone(), projection);
            state.draconic.draconic_adaptation_effects.insert(
                child.clone(),
                pcgen_core::dragon_aura::DraconicAdaptationEffect {
                    adaptation: DraconicAdaptation::Ventriloquism,
                    expires,
                    target: target.clone(),
                    shared_from: Some(key.clone()),
                    sharing_rescinded: false,
                },
            );
            castings.push(child.clone());
            facts.push(format!("Shared Ventriloquism {child} for {target}: original CL/DC, sound-origin point and expiration retained; no new SLA activation. Sharing's swift action was paid even if the original attempt failed. Ally speech/language acquisition remains unsupported; ordinary nonspeech vocalization is available."));
        }
        facts.push(format!("Projection {key} at ({x},{y}), expires at second {expires}. Only ordinary vocal sounds can be relocated; no automatic speech, extra volume or known languages are granted."));
        Ok(castings)
    }
    pub fn emit_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        emission: DraconicVentriloquismEmission<'_>,
    ) -> Result<PlayResult, String> {
        let DraconicVentriloquismEmission {
            key,
            sound,
            language,
            normally_vocalizable,
            heard,
            source,
        } = emission;
        projection(d, key)?;
        if !normally_vocalizable
            || sound.trim().is_empty()
            || sound.len() > 2000
            || source.trim().is_empty()
            || source.len() > 1000
            || heard.len() > 100
        {
            return Err("Record an actually produced ordinary vocal sound, its hearing adjudication and bounded listeners".into());
        }
        let speaker = d
            .class_play
            .draconic
            .draconic_adaptation_effects
            .get(key)
            .map(|effect| effect.target.as_str())
            .unwrap_or("self");
        if speaker == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        if speaker != "self" && crate::dragon_adaptation::magic_suppressed(&d.class_play, speaker) {
            return Err("The sharing recipient's adaptation magic is suppressed".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(speaker)
            .ok_or("Register the actual speaker")?;
        if actor.dead
            || actor.unconscious
            || ["unconscious", "paralyzed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, speaker, name))
        {
            return Err("The source cannot produce this vocalization".into());
        }
        if let Some(language) = language {
            if speaker != "self" {
                return Err("Shared ally speech requires a native known-language acquisition record; only nonspeech vocal sounds are currently supported".into());
            }
            let snapshot = self.evaluate(d);
            if !snapshot.is_available()
                || !snapshot
                    .languages
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(language))
            {
                return Err("Ventriloquism speech requires a known language".into());
            }
        }
        if heard.iter().any(|listener| {
            d.class_play
                .scene
                .actors
                .get(listener)
                .is_none_or(|actor| actor.dead)
                || ["deaf", "deafened"]
                    .iter()
                    .any(|name| crate::combat::condition(&d.class_play, listener, name))
        }) {
            return Err(
                "Register living actual listeners without a current deafness condition".into(),
            );
        }
        let mut state = d.class_play.clone();
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or("Projection unavailable")?;
        effect.utterances.push(sound.into());
        effect.heard.extend(heard);
        crate::feature_resolution::finish(state,true,vec![format!("{key}: actual speaker {speaker}, vocalization relocated, hearing adjudication {source}. Ordinary speech/sound action timing remains external; no second SLA activation or slot was charged. Disbelievers still hear it.")])
    }
    pub fn disbelieve_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        key: &str,
        listener: &str,
        die: u32,
        interaction_confirmed: bool,
    ) -> Result<PlayResult, String> {
        self.disbelieve_draconic_ventriloquism_with_warning(
            d,
            key,
            listener,
            die,
            interaction_confirmed,
            false,
        )
    }
    pub fn disbelieve_draconic_ventriloquism_with_warning(
        &self,
        d: &CharacterDraft,
        key: &str,
        listener: &str,
        die: u32,
        interaction_confirmed: bool,
        use_warning: bool,
    ) -> Result<PlayResult, String> {
        let effect = projection(d, key)?;
        if !effect.heard.contains(listener)
            || effect.disbelief.get(listener) == Some(&true)
            || !(1..=20).contains(&die)
        {
            return Err("Require an actual listener who has not already recognized the illusion and a fresh Will d20".into());
        }
        if use_warning {
            if !effect.warnings.contains_key(listener) || effect.warning_saves.contains(listener) {
                return Err("A communicated warning grants one unused +4 disbelief save per listener/projection".into());
            }
        } else if !interaction_confirmed || effect.disbelief.contains_key(listener) {
            return Err(
                "Require qualifying interaction and an unused ordinary disbelief attempt".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or("Register the listener")?;
        if listener == "self"
            || actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, listener, "unconscious")
        {
            return Err("The creator needs no disbelief roll; another listener must be conscious and able to interact".into());
        }
        let dc = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .ok_or("Original projection source unavailable")?
            .save_dc;
        let extra = if use_warning { 4 } else { 0 };
        let bonus =
            crate::feature_resolution::save_bonus(d, listener, pcgen_core::magic::SaveKind::Will)?
                .checked_add(extra)
                .ok_or("Disbelief bonus overflow")?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            listener,
            die,
            bonus,
            i64::from(dc),
        );
        let mut state = d.class_play.clone();
        state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or("Projection unavailable")?
            .disbelief
            .insert(listener.into(), saved);
        if use_warning {
            state
                .draconic
                .draconic_ventriloquism
                .get_mut(key)
                .ok_or("Projection unavailable")?
                .warning_saves
                .insert(listener.into());
        }
        crate::feature_resolution::finish(state,saved,vec![format!("{listener}: projection {key}, Will {die}{bonus:+} vs frozen DC {dc}, disbelief {saved}; communicated warning bonus {extra}. Success recognizes an illusion but does not stop hearing it. No SR check or other listeners' save is consumed.")])
    }
    pub fn record_ventriloquism_proof(
        &self,
        d: &CharacterDraft,
        key: &str,
        listener: &str,
        source: &str,
        proof_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let effect = evidence_projection(d, key)?;
        if !proof_confirmed
            || source.trim().is_empty()
            || source.len() > 1000
            || listener != "self" && !effect.heard.contains(listener)
        {
            return Err("Identify actual proof faced by an existing listener (or the creator), not a mere suspicion or warning".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or("Register the observer")?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, listener, "unconscious")
            || effect.disbelief.get(listener) == Some(&true)
        {
            return Err(
                "A conscious observer not already recorded as recognizing the illusion is required"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or("Projection unavailable")?;
        let prior = effect.disbelief.insert(listener.into(), true);
        effect
            .proof_evidence
            .push(pcgen_core::dragon_aura::IllusionProof {
                listener: listener.into(),
                source: source.into(),
                prior_disbelief: prior,
                seconds,
            });
        crate::feature_resolution::finish(state,true,vec![format!("{listener}: proof of projection {key}'s illusion recorded from {source}; no saving throw or action cost is invented. Prior failed disbelief does not defeat proof. Sound remains audible; proof/communication acquisition was externally adjudicated.")])
    }
    pub fn record_ventriloquism_warning(
        &self,
        d: &CharacterDraft,
        key: &str,
        from: &str,
        listener: &str,
        source: &str,
        communicated: bool,
    ) -> Result<PlayResult, String> {
        let effect = evidence_projection(d, key)?;
        if !communicated
            || source.trim().is_empty()
            || source.len() > 1000
            || from == listener
            || listener == "self"
            || effect.disbelief.get(from) != Some(&true)
            || !effect.heard.contains(listener)
            || effect.disbelief.get(listener) == Some(&true)
            || effect.warnings.contains_key(listener)
        {
            return Err("A recorded disbeliever must actually communicate to a different existing listener; duplicate warnings grant no extra roll and the creator needs none".into());
        }
        for actor in [from, listener] {
            if d.class_play
                .scene
                .actors
                .get(actor)
                .is_none_or(|actor| actor.dead || actor.unconscious)
                || crate::combat::condition(&d.class_play, actor, "unconscious")
            {
                return Err("Conscious living communication participants are required".into());
            }
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or("Projection unavailable")?
            .warnings
            .insert(
                listener.into(),
                pcgen_core::dragon_aura::IllusionWarning {
                    from: from.into(),
                    source: source.into(),
                    seconds,
                },
            );
        crate::feature_resolution::finish(state,true,vec![format!("{from} communicated successful disbelief of {key} to {listener}: one +4 save granted, including after a prior ordinary failure. Does not stack repeated warnings or automatically succeed. Communication delivery/action costs were externally resolved: {source}.")])
    }
    pub fn record_ventriloquism_suppression(
        &self,
        d: &CharacterDraft,
        key: &str,
        source: &str,
        present: bool,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(
                "Identify the actual suppression source affecting this projected effect".into(),
            );
        }
        let mut state = d.class_play.clone();
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or("Select a projection")?;
        if present {
            effect.suppression_sources.insert(source.trim().into());
        } else if !effect.suppression_sources.remove(source.trim()) {
            return Err("No matching suppression source on this projection".into());
        }
        crate::feature_resolution::finish(state,true,vec![format!("Projection {key} suppression source {source}, present {present}; other projections/sources and original expiry remain independent. Point/area geometry was adjudicated externally.")])
    }
    pub fn dismiss_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        key: &str,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        if d.class_play
            .draconic
            .draconic_ventriloquism
            .get(key)
            .is_none_or(|effect| effect.expires <= d.class_play.scene.encounter.seconds)
            || d.class_play
                .scene
                .cast_effects
                .get(key)
                .is_none_or(|cast| cast.ended)
        {
            return Err("Select an existing unexpired, unended projection".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state
            .scene
            .cast_effects
            .get_mut(key)
            .ok_or("Projection source unavailable")?
            .ended = true;
        crate::feature_resolution::finish(state,true,vec![format!("Projection {key} dismissed as a standard action; source/utterance/disbelief history retained, no activation refund.")])
    }
}
