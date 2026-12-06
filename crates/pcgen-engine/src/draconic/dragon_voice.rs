//! PHB II p.13 / SRD Ventriloquism: source-bound figment and listener disbelief.
use crate::{
    class_play::PlayResult,
    dragon_adaptation::{
        draconic_sla_cl_and_dc_checked, record_draconic_sla_base_casting_checked,
        resolve_draconic_sla_checks_checked, DraconicSlaTiming,
    },
    dragon_aura::validate_adaptation_sharing_recipients_checked,
    primitives::sla::finish_checked,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    dragon_aura::{DraconicAdaptation, VentriloquismProjection},
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Default)]
pub struct DraconicVentriloquismActivation<'a> {
    pub x: i32,
    pub y: i32,
    pub line_of_effect: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    pub recipients: Option<&'a BTreeSet<String>>,
}

#[derive(Debug, Clone)]
pub struct DraconicVentriloquismEmission<'a> {
    pub key: &'a str,
    pub sound: &'a str,
    pub language: Option<&'a str>,
    pub normally_vocalizable: bool,
    pub heard: BTreeSet<String>,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct VentriloquismProjectionSpec<'a> {
    x: i32,
    y: i32,
    cl: i32,
    dc: i32,
    recipients: &'a BTreeSet<String>,
}

struct VentriloquismDispelCheck {
    actor_id: String,
    own: bool,
    capped_cl: i32,
    dc: i64,
}

fn require_projection_sharing_live(d: &CharacterDraft, key: &str) -> EngineResult<()> {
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
            return Err(EngineError::rule_failure(
                "The original projection or its sharing has ended",
            ));
        }
    }
    Ok(())
}

fn projection<'a>(d: &'a CharacterDraft, key: &str) -> EngineResult<&'a VentriloquismProjection> {
    require_projection_sharing_live(d, key)?;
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
        .ok_or_else(|| {
            EngineError::rule_failure("Select an active, unsuppressed Ventriloquism source")
        })
}

fn evidence_projection<'a>(
    d: &'a CharacterDraft,
    key: &str,
) -> EngineResult<&'a VentriloquismProjection> {
    require_projection_sharing_live(d, key)?;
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
        .ok_or_else(|| {
            EngineError::rule_failure(
                "Select an unexpired, unended projection known to the participants",
            )
        })
}

fn cast_effect_caster(cast: &pcgen_core::class_play::CastEffect) -> String {
    cast.caster_actor
        .clone()
        .unwrap_or_else(|| match &cast.origin {
            pcgen_core::class_play::EffectOrigin::Spell => "self".into(),
            pcgen_core::class_play::EffectOrigin::SpellLike { actor_id, .. } => actor_id.clone(),
        })
}

impl Engine {
    fn validate_ventriloquism_dispel_checked(
        &self,
        d: &CharacterDraft,
        projection_id: &str,
        effect: &VentriloquismProjection,
        dispel_id: &str,
    ) -> EngineResult<VentriloquismDispelCheck> {
        let original = d
            .class_play
            .scene
            .cast_effects
            .get(projection_id)
            .ok_or_else(|| EngineError::rule_failure("Projection source unavailable"))?;
        let dispel = d
            .class_play
            .scene
            .cast_effects
            .get(dispel_id)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Cast and record Dispel Magic before resolving its target",
                )
            })?;
        if dispel.ended
            || dispel.round >= dispel.rounds
            || !dispel.resolved.is_empty()
            || dispel.requires_touch
            || dispel.native_ranged_attack_required
        {
            return Err(EngineError::rule_failure(
                "Select an unused completed non-touch Dispel Magic delivery",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&dispel.spell)
                    || spell.id.eq_ignore_ascii_case(&dispel.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Dispel spell definition unavailable"))?;
        if !matches!(
            definition.name.to_ascii_lowercase().as_str(),
            "dispel magic"
                | "greater dispel magic"
                | "dispel magic, greater"
                | "dispel magic (greater)"
        ) {
            return Err(EngineError::rule_failure(
                "This point-targeted path supports Dispel Magic and Greater Dispel Magic",
            ));
        }
        let maximum = match &dispel.impact {
            Some(pcgen_core::combat::TouchImpact::Dispel { maximum_bonus }) => {
                i32::try_from(*maximum_bonus)
                    .map_err(|_| EngineError::overflow("Dispel bonus cap overflow"))?
            }
            _ => {
                return Err(EngineError::rule_failure(
                    "Structured dispel impact required",
                ))
            }
        };
        let actor_id = cast_effect_caster(dispel);
        let actor = d.class_play.scene.actors.get(&actor_id).ok_or_else(|| {
            EngineError::missing_evidence("Register the dispeller's source actor")
        })?;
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
        if !self
            .spell_reaches_between_planes(source_plane, effect_plane, &dispel.spell)
            .map_err(EngineError::from_legacy)?
        {
            return Err(EngineError::rule_failure(
                "The dispel cannot reach the projected effect across these planes",
            ));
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
        .ok_or_else(|| EngineError::rule_data("Dispel range unavailable"))?;
        let mut point = actor.clone();
        point.x = effect.x;
        point.y = effect.y;
        point.space = 1;
        if crate::targeting::distance(actor, &point) > range {
            return Err(EngineError::rule_failure(
                "Projected effect is outside this dispel's range",
            ));
        }
        let own = actor_id == cast_effect_caster(original);
        Ok(VentriloquismDispelCheck {
            actor_id,
            own,
            capped_cl: dispel.caster_level.min(maximum),
            dc: 11i64 + i64::from(original.caster_level),
        })
    }

    pub fn dispel_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        projection_id: &str,
        dispel_id: &str,
        die: Option<u32>,
        legal_effect_path: bool,
    ) -> EngineResult<PlayResult> {
        let effect = evidence_projection(d, projection_id)?;
        if !legal_effect_path {
            return Err(EngineError::rule_failure(
                "Resolve line of effect and any suppression interaction at the projected effect before targeted dispel",
            ));
        }
        let check =
            self.validate_ventriloquism_dispel_checked(d, projection_id, effect, dispel_id)?;
        let passed = if check.own {
            true
        } else {
            let die = die
                .filter(|die| (1..=20).contains(die))
                .ok_or_else(|| EngineError::invalid_input("Supply the dispel-check d20"))?;
            i64::from(die) + i64::from(check.capped_cl) >= check.dc
        };
        let mut state = d.class_play.clone();
        if passed {
            state
                .scene
                .cast_effects
                .get_mut(projection_id)
                .ok_or_else(|| EngineError::rule_failure("Projection source disappeared"))?
                .ended = true;
        }
        let facts = vec![format!(
            "Targeted dispel {dispel_id} against projection {projection_id} at ({},{}): source caster {}, original-caster automatic success {}, check {:?} + capped CL {} against DC {}, success {passed}. Natural 1/20 do not determine a dispel check. Existing casting delivery consumed once; no second action, slot, component or SR/save. Projection history retained.",
            effect.x, effect.y, check.actor_id, check.own, die, check.capped_cl, check.dc
        )];
        let delivery = state
            .scene
            .cast_effects
            .get_mut(dispel_id)
            .ok_or_else(|| EngineError::rule_failure("Dispel source disappeared"))?;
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
        finish_checked(state, passed, facts)
    }

    pub fn activate_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        line_of_effect: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
    ) -> EngineResult<PlayResult> {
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
    ) -> EngineResult<PlayResult> {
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
    ) -> EngineResult<PlayResult> {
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
    ) -> EngineResult<PlayResult> {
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
        let empty_recipients = BTreeSet::new();
        let recipients = recipients.unwrap_or(&empty_recipients);
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        if crate::dragon_aura::adaptation(self.pack(), d) != Some(DraconicAdaptation::Ventriloquism)
            || crate::dragon_adaptation::magic_suppressed(&d.class_play, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed blue Draconic Adaptation and concentration capability",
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
        {
            return Err(EngineError::rule_failure(
                "A conscious, capable caster is required",
            ));
        }
        if recipients.len() > 100
            || !recipients.is_empty() && d.level_in_class("Dragon Shaman") < 13
        {
            return Err(EngineError::rule_failure(
                "Ventriloquism sharing requires Dragon Shaman 13+ and at most 100 allies",
            ));
        }
        validate_adaptation_sharing_recipients_checked(
            &d.class_play,
            actor,
            recipients,
            true,
            "Register every adaptation recipient",
            "Select separate living allies within 30 feet at activation",
        )?;
        if !line_of_effect || x.unsigned_abs() > 100000 || y.unsigned_abs() > 100000 {
            return Err(EngineError::invalid_input(
                "Confirm line of effect to a bounded sound-origin point",
            ));
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::rule_failure(
                "Resolve activation provocation/disruption or supply defensive Concentration",
            ));
        }
        let (cl, dc, _) = draconic_sla_cl_and_dc_checked(self, d, 1)?;
        let mut point = actor.clone();
        point.x = x;
        point.y = y;
        point.space = 1;
        if u64::from(crate::targeting::distance(actor, &point))
            > 25 + 5
                * (u64::try_from(cl).map_err(|_| EngineError::rule_failure("Negative CL"))? / 2)
        {
            return Err(EngineError::rule_failure(
                "Ventriloquism's origin must be within close range at activation",
            ));
        }
        let mut state = d.class_play.clone();
        let mut injury_facts = Vec::new();
        let passed = resolve_draconic_sla_checks_checked(
            self,
            d,
            &mut state,
            &DraconicSlaTiming {
                spell_level: 1,
                defensive_die,
                defensive_event: format!("ventriloquism-defensive:{}", d.class_play.revision),
                defensive_source: "Actual defensive Ventriloquism activation".into(),
                injuries,
                environment,
                immediate_action: false,
                has_recipients: !recipients.is_empty(),
                discharge_reason: "Ventriloquism SLA activated",
            },
            None,
            &mut injury_facts,
        )?;
        let mut facts = vec![format!(
            "Ventriloquism adaptation: at-will standard-action attempt, CL {cl}, Will disbelief DC {dc}, Concentration success {passed}; no slot, focus, component, XP or ASF. Standard action spent even on an executed Concentration failure."
        )];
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
        finish_checked(state, passed, facts)
    }

    fn record_ventriloquism_projections(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        spec: VentriloquismProjectionSpec<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<Vec<String>> {
        let VentriloquismProjectionSpec {
            x,
            y,
            cl,
            dc,
            recipients,
        } = spec;
        let mut castings = Vec::new();
        let key = record_draconic_sla_base_casting_checked(
            self,
            d,
            state,
            "Ventriloquism",
            cl,
            dc,
            "Projection casting unavailable",
        )?;
        castings.push(key.clone());
        let cast = state
            .scene
            .cast_effects
            .get_mut(&key)
            .ok_or_else(|| EngineError::rule_failure("Projection casting unavailable"))?;
        cast.bound_target = None;
        cast.defense = None;
        cast.impact = None;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(
                u64::try_from(cl)
                    .map_err(|_| EngineError::rule_failure("Negative CL"))?
                    .checked_mul(60)
                    .ok_or_else(|| EngineError::overflow("Duration overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Duration overflow"))?;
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
                .ok_or_else(|| EngineError::rule_failure("Original projection unavailable"))?
                .clone();
            state.scene.cast_effects.insert(child.clone(), shared);
            let plane = crate::monk_actions::actor_plane(state, "self");
            state.scene.casting_planes.insert(child.clone(), plane);
            let projection = state
                .draconic
                .draconic_ventriloquism
                .get(&key)
                .ok_or_else(|| EngineError::rule_failure("Original projection unavailable"))?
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
            facts.push(format!(
                "Shared Ventriloquism {child} for {target}: original CL/DC, sound-origin point and expiration retained; no new SLA activation. Sharing's swift action was paid even if the original attempt failed. Ally speech/language acquisition remains unsupported; ordinary nonspeech vocalization is available."
            ));
        }
        facts.push(format!(
            "Projection {key} at ({x},{y}), expires at second {expires}. Only ordinary vocal sounds can be relocated; no automatic speech, extra volume or known languages are granted."
        ));
        Ok(castings)
    }

    pub fn emit_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        emission: DraconicVentriloquismEmission<'_>,
    ) -> EngineResult<PlayResult> {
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
            return Err(EngineError::invalid_input(
                "Record an actually produced ordinary vocal sound, its hearing adjudication and bounded listeners",
            ));
        }
        let speaker = d
            .class_play
            .draconic
            .draconic_adaptation_effects
            .get(key)
            .map(|effect| effect.target.as_str())
            .unwrap_or("self");
        if speaker == "self" {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        }
        if speaker != "self" && crate::dragon_adaptation::magic_suppressed(&d.class_play, speaker) {
            return Err(EngineError::rule_failure(
                "The sharing recipient's adaptation magic is suppressed",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(speaker)
            .ok_or_else(|| EngineError::missing_evidence("Register the actual speaker"))?;
        if actor.dead
            || actor.unconscious
            || ["unconscious", "paralyzed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, speaker, name))
        {
            return Err(EngineError::rule_failure(
                "The source cannot produce this vocalization",
            ));
        }
        if let Some(language) = language {
            if speaker != "self" {
                return Err(EngineError::not_implemented(
                    "Shared ally speech requires a native known-language acquisition record; only nonspeech vocal sounds are currently supported",
                ));
            }
            let snapshot = self.evaluate(d);
            if !snapshot.is_available()
                || !snapshot
                    .languages
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(language))
            {
                return Err(EngineError::rule_failure(
                    "Ventriloquism speech requires a known language",
                ));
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
            return Err(EngineError::rule_failure(
                "Register living actual listeners without a current deafness condition",
            ));
        }
        let mut state = d.class_play.clone();
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Projection unavailable"))?;
        effect.utterances.push(sound.into());
        effect.heard.extend(heard);
        finish_checked(
            state,
            true,
            vec![format!(
                "{key}: actual speaker {speaker}, vocalization relocated, hearing adjudication {source}. Ordinary speech/sound action timing remains external; no second SLA activation or slot was charged. Disbelievers still hear it."
            )],
        )
    }

    pub fn disbelieve_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        key: &str,
        listener: &str,
        die: u32,
        interaction_confirmed: bool,
    ) -> EngineResult<PlayResult> {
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
    ) -> EngineResult<PlayResult> {
        let effect = projection(d, key)?;
        if !effect.heard.contains(listener)
            || effect.disbelief.get(listener) == Some(&true)
            || !(1..=20).contains(&die)
        {
            return Err(EngineError::rule_failure(
                "Require an actual listener who has not already recognized the illusion and a fresh Will d20",
            ));
        }
        if use_warning {
            if !effect.warnings.contains_key(listener) || effect.warning_saves.contains(listener) {
                return Err(EngineError::rule_failure(
                    "A communicated warning grants one unused +4 disbelief save per listener/projection",
                ));
            }
        } else if !interaction_confirmed || effect.disbelief.contains_key(listener) {
            return Err(EngineError::rule_failure(
                "Require qualifying interaction and an unused ordinary disbelief attempt",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or_else(|| EngineError::missing_evidence("Register the listener"))?;
        if listener == "self"
            || actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, listener, "unconscious")
        {
            return Err(EngineError::rule_failure(
                "The creator needs no disbelief roll; another listener must be conscious and able to interact",
            ));
        }
        let dc = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .ok_or_else(|| EngineError::rule_failure("Original projection source unavailable"))?
            .save_dc;
        let extra = if use_warning { 4 } else { 0 };
        let bonus =
            crate::feature_resolution::save_bonus(d, listener, pcgen_core::magic::SaveKind::Will)
                .map_err(EngineError::from_legacy)?
                .checked_add(extra)
                .ok_or_else(|| EngineError::overflow("Disbelief bonus overflow"))?;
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
            .ok_or_else(|| EngineError::rule_failure("Projection unavailable"))?
            .disbelief
            .insert(listener.into(), saved);
        if use_warning {
            state
                .draconic
                .draconic_ventriloquism
                .get_mut(key)
                .ok_or_else(|| EngineError::rule_failure("Projection unavailable"))?
                .warning_saves
                .insert(listener.into());
        }
        finish_checked(
            state,
            saved,
            vec![format!(
                "{listener}: projection {key}, Will {die}{bonus:+} vs frozen DC {dc}, disbelief {saved}; communicated warning bonus {extra}. Success recognizes an illusion but does not stop hearing it. No SR check or other listeners' save is consumed."
            )],
        )
    }

    pub fn record_ventriloquism_proof(
        &self,
        d: &CharacterDraft,
        key: &str,
        listener: &str,
        source: &str,
        proof_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let effect = evidence_projection(d, key)?;
        if !proof_confirmed
            || source.trim().is_empty()
            || source.len() > 1000
            || listener != "self" && !effect.heard.contains(listener)
        {
            return Err(EngineError::rule_failure(
                "Identify actual proof faced by an existing listener (or the creator), not a mere suspicion or warning",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or_else(|| EngineError::missing_evidence("Register the observer"))?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, listener, "unconscious")
            || effect.disbelief.get(listener) == Some(&true)
        {
            return Err(EngineError::rule_failure(
                "A conscious observer not already recorded as recognizing the illusion is required",
            ));
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Projection unavailable"))?;
        let prior = effect.disbelief.insert(listener.into(), true);
        effect
            .proof_evidence
            .push(pcgen_core::dragon_aura::IllusionProof {
                listener: listener.into(),
                source: source.into(),
                prior_disbelief: prior,
                seconds,
            });
        finish_checked(
            state,
            true,
            vec![format!(
                "{listener}: proof of projection {key}'s illusion recorded from {source}; no saving throw or action cost is invented. Prior failed disbelief does not defeat proof. Sound remains audible; proof/communication acquisition was externally adjudicated."
            )],
        )
    }

    pub fn record_ventriloquism_warning(
        &self,
        d: &CharacterDraft,
        key: &str,
        from: &str,
        listener: &str,
        source: &str,
        communicated: bool,
    ) -> EngineResult<PlayResult> {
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
            return Err(EngineError::rule_failure(
                "A recorded disbeliever must actually communicate to a different existing listener; duplicate warnings grant no extra roll and the creator needs none",
            ));
        }
        for actor in [from, listener] {
            if d.class_play
                .scene
                .actors
                .get(actor)
                .is_none_or(|actor| actor.dead || actor.unconscious)
                || crate::combat::condition(&d.class_play, actor, "unconscious")
            {
                return Err(EngineError::rule_failure(
                    "Conscious living communication participants are required",
                ));
            }
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Projection unavailable"))?
            .warnings
            .insert(
                listener.into(),
                pcgen_core::dragon_aura::IllusionWarning {
                    from: from.into(),
                    source: source.into(),
                    seconds,
                },
            );
        finish_checked(
            state,
            true,
            vec![format!(
                "{from} communicated successful disbelief of {key} to {listener}: one +4 save granted, including after a prior ordinary failure. Does not stack repeated warnings or automatically succeed. Communication delivery/action costs were externally resolved: {source}."
            )],
        )
    }

    pub fn record_ventriloquism_suppression(
        &self,
        d: &CharacterDraft,
        key: &str,
        source: &str,
        present: bool,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the actual suppression source affecting this projected effect",
            ));
        }
        let mut state = d.class_play.clone();
        let effect = state
            .draconic
            .draconic_ventriloquism
            .get_mut(key)
            .ok_or_else(|| EngineError::invalid_input("Select a projection"))?;
        if present {
            effect.suppression_sources.insert(source.trim().into());
        } else if !effect.suppression_sources.remove(source.trim()) {
            return Err(EngineError::invalid_input(
                "No matching suppression source on this projection",
            ));
        }
        finish_checked(
            state,
            true,
            vec![format!(
                "Projection {key} suppression source {source}, present {present}; other projections/sources and original expiry remain independent. Point/area geometry was adjudicated externally."
            )],
        )
    }

    pub fn dismiss_draconic_ventriloquism(
        &self,
        d: &CharacterDraft,
        key: &str,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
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
            return Err(EngineError::rule_failure(
                "Select an existing unexpired, unended projection",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state
            .scene
            .cast_effects
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Projection source unavailable"))?
            .ended = true;
        finish_checked(
            state,
            true,
            vec![format!(
                "Projection {key} dismissed as a standard action; source/utterance/disbelief history retained, no activation refund."
            )],
        )
    }
}
