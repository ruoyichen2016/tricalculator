//! PHB/SRD light spells and CPsi p.12: intentional opposing-effect dispelling.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, reject_unimpl, ActionCost, AuraContext, LegacyExt, MantleAuraEngine,
    MantleGate, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, EffectOrigin, TargetBody},
    magic::{CastRequest, DivineMindAura, LightDispelOutcome, NativeIllumination, SpellRule},
};

fn spell_kind(name: &str) -> Option<bool> {
    match name.trim().to_ascii_lowercase().as_str() {
        "light" | "daylight" => Some(true),
        "darkness" | "deeper darkness" => Some(false),
        _ => None,
    }
}

fn active_illumination<'a>(d: &'a CharacterDraft, casting: &str) -> Option<&'a NativeIllumination> {
    d.class_play
        .scene
        .native_illumination
        .get(casting)
        .filter(|e| e.ended.is_none() && e.expires > d.class_play.scene.encounter.seconds)
}

pub(crate) fn dispel_candidates(state: &ClassPlay, target: &str) -> Vec<(i32, String)> {
    state
        .scene
        .native_illumination
        .values()
        .filter(|e| {
            e.anchor == target && e.ended.is_none() && e.expires > state.scene.encounter.seconds
        })
        .filter_map(|e| {
            state
                .scene
                .cast_effects
                .get(&e.casting)
                .map(|cast| (cast.caster_level, e.casting.clone()))
        })
        .collect()
}

pub(crate) fn end_source_target(state: &mut ClassPlay, casting: &str, target: &str, reason: &str) {
    let now = state.scene.encounter.seconds;
    if let Some(effect) = state
        .scene
        .native_illumination
        .get_mut(casting)
        .filter(|effect| effect.anchor == target && effect.ended.is_none())
    {
        effect.ended = Some((now, reason.into()));
    }
}

impl Engine {
    fn light_spell_definition(&self, spell: &str) -> EngineResult<(String, bool)> {
        let def = AuraContext::find_spell(self, spell, "Unknown illumination spell")?;
        let light = spell_kind(&def.name).or_unimpl(
            "This illumination lifecycle supports Light, Daylight, Darkness and Deeper Darkness",
        )?;
        let (want, forbid) = if light {
            ("Light", "Darkness")
        } else {
            ("Darkness", "Light")
        };
        reject_rule(
            def.is_psionic
                || !def.descriptors.iter().any(|v| v.eq_ignore_ascii_case(want))
                || def.descriptors.iter().any(|v| v.eq_ignore_ascii_case(forbid)),
            "Use a native spell definition with exactly the applicable Light or Darkness descriptor; powers and mixed descriptors need their own rules",
        )?;
        Ok((def.name.clone(), light))
    }

    fn require_light_object(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> EngineResult<()> {
        self.light_spell_definition(&request.spell)?;
        MantleGate::require_source(
            source,
            true,
            4000,
            "Record the accessible object's identity, touch and illumination source circumstances",
        )?;
        reject_rule(
            request.quiescent
                || request.tapestry
                || request.tapestry_targets.is_some()
                || request.spellguard_touch,
            "Illumination uses its own native object touch, without storage, tapestry recipients or Spellguard conversion",
        )?;
        reject_input(
            request.target.as_deref().is_some_and(|t| t != anchor),
            "The casting target must be the selected illumination object",
        )?;
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_own_turn(
            "Open the actual own turn before casting and touching the illumination object",
        )?;
        gate.require_action_available()?;
        gate.require_attention()?;
        ctx.require_same_plane("self", anchor)?;
        let caster = ctx.actor("self", "Register self")?;
        let object = ctx.actor(anchor, "Register the illumination object")?;
        reject_rule(
            object.body != TargetBody::Object
                || object.dead
                || !object.willing
                || crate::targeting::distance(caster, object) > caster.touch_reach_feet
                || !AuraContext::has_line_of_effect(object.path),
            "Require an accessible registered object in actual touch reach with a clear line of effect; contested contact and a creature used as the object are unsupported",
        )?;
        reject_unimpl(
            crate::spirit_form::incorporeal(&d.class_play, "self"),
            "Resolve incorporeal object contact before establishing or dispelling this illumination",
        )
    }

    fn illumination_cast(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.require_light_object(d, request, anchor, source)?;
        let mut request = request.clone();
        request.target = Some(anchor.into());
        let result = self.cast_and_record(d, &request)?;
        if !result.success {
            return Ok(result);
        }
        let charge =
            result.state.combat.tactics.channel.as_ref().or_rule(
                "Successful illumination casting did not establish its native touch charge",
            )?;
        reject_rule(
            d.class_play
                .scene
                .cast_effects
                .contains_key(&charge.casting)
                || charge.remaining != 1
                || charge.mode != pcgen_core::tactics::ChargeMode::Touch,
            "Illumination requires this casting's new single native touch charge",
        )?;
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&charge.casting)
            .or_rule("Native illumination casting unavailable")?;
        reject_rule(
            !matches!(cast.origin, EffectOrigin::Spell)
                || cast.caster_actor.as_deref().unwrap_or("self") != "self"
                || cast.original_effective_spell_level.is_none()
                || cast.original_resource_spell_level.is_none(),
            "Illumination requires a native spell casting with original effective and paid resource levels",
        )?;
        Ok(result)
    }

    /// Cast normally, then use the casting turn's permitted object touch.
    pub fn cast_native_illumination_checked(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let (name, _) = self.light_spell_definition(&request.spell)?;
        let mut result = self.illumination_cast(d, request, anchor, source)?;
        if !result.success {
            return Ok(result);
        }
        let casting = result
            .state
            .combat
            .tactics
            .channel
            .as_ref()
            .or_rule("Illumination charge unavailable")?
            .casting
            .clone();
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&casting)
            .or_rule("Illumination casting unavailable")?;
        let level = u64::try_from(cast.caster_level)
            .ok()
            .filter(|v| *v > 0)
            .or_input("Illumination requires positive caster level")?;
        reject_rule(
            cast.prepared_metamagic.contains(&SpellRule::Persistent),
            "Touch-range illumination cannot receive Persistent Spell through this operation",
        )?;
        let per_level = if name.eq_ignore_ascii_case("Deeper Darkness") {
            86400
        } else {
            600
        };
        let duration = level
            .checked_mul(per_level)
            .and_then(|s| s.checked_mul(u64::from(cast.duration_multiplier)))
            .or_overflow("Illumination duration overflow")?;
        let now = result.state.scene.encounter.seconds;
        let expires = AuraContext::checked_expiry(now, duration, "Illumination expiry overflow")?;
        result.state.scene.native_illumination.insert(
            casting.clone(),
            NativeIllumination {
                casting: casting.clone(),
                anchor: anchor.into(),
                started: now,
                expires,
                ended: None,
                source: source.trim().into(),
            },
        );
        if let Some(fact) = crate::touch_charges::discharge(
            &mut result.state,
            "Native illumination delivered to its object",
        ) {
            result.facts.push(fact);
        }
        result.facts.push(format!("{name} source {casting} established on {anchor} until second {expires}; original spell, casting resources, effective level and caster level retained. Object touch uses the casting turn's delivery without a second standard action. Covering, overlap, moving illumination and automatic visual concealment remain separate scene rules. Source: {source}"));
        Ok(result)
    }
    pub fn cast_native_illumination(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.cast_native_illumination_checked(d, request, anchor, source)
            .map_err(Into::into)
    }

    /// Deliberately dispel one opposite-descriptor source; merely overlapping
    /// two illumination areas never enters this transition.
    pub fn cast_light_to_dispel_checked(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        target_casting: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let (_, light) = self.light_spell_definition(&request.spell)?;
        let target = active_illumination(d, target_casting)
            .or_missing("Choose an active native illumination source")?;
        let target_spell = d
            .class_play
            .scene
            .cast_effects
            .get(target_casting)
            .or_missing("Original illumination casting unavailable")?;
        let (_, target_light) = self.light_spell_definition(&target_spell.spell)?;
        reject_rule(
            target_light == light,
            "A light/darkness dispel requires opposing descriptors",
        )?;
        reject_unimpl(
            !matches!(target_spell.origin, EffectOrigin::Spell),
            "Opposing spell-like illumination needs its own spell-level and dispelling rules",
        )?;
        let target_level = target_spell.original_effective_spell_level.or_missing(
            "Original opposing effective spell level missing; slot cost or current class level cannot replace it",
        )?;
        let mut result = self.illumination_cast(d, request, &target.anchor, source)?;
        if !result.success {
            return Ok(result);
        }
        let counter_casting = result
            .state
            .combat
            .tactics
            .channel
            .as_ref()
            .or_rule("New dispelling charge unavailable")?
            .casting
            .clone();
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&counter_casting)
            .or_rule("New dispelling spell unavailable")?;
        let effective_level = cast
            .original_effective_spell_level
            .or_missing("Original dispelling effective level unavailable")?;
        let context = MantleAuraEngine::draft_with_state(d, &result.state);
        let aura_bonus = u32::from(
            crate::divine_mind::basic_aura_bonus(
                &context,
                "self",
                DivineMindAura::LightAndDarkness,
            ) > 0,
        );
        let countering_level = effective_level
            .checked_add(aura_bonus)
            .or_overflow("Countering spell level overflow")?;
        let dispelled = countering_level >= target_level;
        if dispelled {
            end_source_target(
                &mut result.state,
                target_casting,
                &target.anchor,
                &format!("Opposing illumination dispelled by {counter_casting}: {source}"),
            );
        }
        if let Some(fact) = crate::touch_charges::discharge(
            &mut result.state,
            "One intentional opposing illumination dispel attempted",
        ) {
            result.facts.push(fact);
        }
        let seconds = result.state.scene.encounter.seconds;
        result.state.scene.light_dispels.insert(
            counter_casting.clone(),
            LightDispelOutcome {
                counter_casting: counter_casting.clone(),
                target_casting: target_casting.into(),
                seconds,
                effective_level,
                aura_bonus,
                target_level,
                dispelled,
                source: source.trim().into(),
            },
        );
        result.success = dispelled;
        result.facts.push(format!("Intentional light/darkness dispel {counter_casting} against {target_casting}: effective spell level {effective_level} + aura {aura_bonus} = {countering_level} against {target_level}; dispelled {dispelled}. Casting resources and delivery are consumed on either outcome; no second illumination effect is created. The aura changes only this opposing-effect comparison, not slot cost, save DC, caster level, duration or other dispel checks. Daylight area overlap is not a dispel. Source: {source}"));
        Ok(result)
    }
    pub fn cast_light_to_dispel(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        target_casting: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.cast_light_to_dispel_checked(d, request, target_casting, source)
            .map_err(Into::into)
    }

    pub fn dismiss_native_illumination_checked(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        MantleGate::require_source(
            source,
            true,
            4000,
            "Record the actual illumination dismissal and source",
        )?;
        let effect =
            active_illumination(d, casting).or_rule("No active native illumination to dismiss")?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .or_missing("Original illumination casting unavailable")?;
        self.light_spell_definition(&cast.spell)?;
        reject_rule(
            cast.caster_actor.as_deref().unwrap_or("self") != "self"
                || !matches!(cast.origin, EffectOrigin::Spell),
            "Only the original native caster may dismiss this illumination",
        )?;
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_own_turn("Open the actual own turn before dismissing illumination")?;
        gate.require_action_available()?;
        gate.require_attention()?;
        crate::combat::require_confusion_spell_allowed(d).engine()?;
        let silent = cast.prepared_metamagic.contains(&SpellRule::Silent);
        let dismissal = pcgen_core::magic::SpellProfile {
            verbal: Some(!silent),
            somatic: Some(silent),
            material_or_focus: Some(false),
            ..Default::default()
        };
        crate::spell_components::require_physical_components(d, &dismissal, &[]).engine()?;
        // Dismissal must be within the original spell's range, here touch.
        let caster = ctx.actor("self", "Register self")?;
        let object = ctx.actor(&effect.anchor, "Register the illuminated object")?;
        ctx.require_same_plane("self", &effect.anchor)?;
        reject_rule(
            crate::targeting::distance(caster, object) > caster.touch_reach_feet,
            "A dismissible touch-range illumination must be within its original caster's touch range",
        )?;
        let mut state = d.class_play.clone();
        MantleGate::spend_action(&mut state, ActionCost::Standard)?;
        end_source_target(
            &mut state,
            casting,
            &effect.anchor,
            &format!("Original caster dismissed illumination: {source}"),
        );
        MantleAuraEngine::finish(state, true, vec![format!("Illumination {casting} dismissed by its original caster using one standard action and {}; original duration, spell use and other illumination sources unchanged. Source: {source}", if silent { "a dismissal gesture" } else { "dismissal words" })])
    }
    pub fn dismiss_native_illumination(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.dismiss_native_illumination_checked(d, casting, source)
            .map_err(Into::into)
    }
}
