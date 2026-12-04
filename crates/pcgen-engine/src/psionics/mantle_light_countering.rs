//! PHB/SRD light spells and CPsi p.12: intentional opposing-effect dispelling.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{ClassPlay, EffectOrigin, TargetBody, TargetPath},
    magic::{CastRequest, DivineMindAura, LightDispelOutcome, NativeIllumination, SpellRule},
};

fn spell_kind(name: &str) -> Option<bool> {
    match name.trim().to_ascii_lowercase().as_str() {
        "light" | "daylight" => Some(true),
        "darkness" | "deeper darkness" => Some(false),
        _ => None,
    }
}

pub(crate) fn dispel_candidates(state: &ClassPlay, target: &str) -> Vec<(i32, String)> {
    state
        .scene
        .native_illumination
        .values()
        .filter(|effect| {
            effect.anchor == target
                && effect.ended.is_none()
                && effect.expires > state.scene.encounter.seconds
        })
        .filter_map(|effect| {
            state
                .scene
                .cast_effects
                .get(&effect.casting)
                .map(|cast| (cast.caster_level, effect.casting.clone()))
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
    fn light_spell_definition(&self, spell: &str) -> Result<(String, bool), String> {
        let definition = self
            .pack()
            .spells
            .values()
            .find(|entry| {
                entry.name.eq_ignore_ascii_case(spell) || entry.id.eq_ignore_ascii_case(spell)
            })
            .ok_or("Unknown illumination spell")?;
        let light = spell_kind(&definition.name).ok_or(
            "This illumination lifecycle supports Light, Daylight, Darkness and Deeper Darkness",
        )?;
        let descriptor = if light { "Light" } else { "Darkness" };
        if definition.is_psionic
            || !definition
                .descriptors
                .iter()
                .any(|value| value.eq_ignore_ascii_case(descriptor))
            || definition
                .descriptors
                .iter()
                .any(|value| value.eq_ignore_ascii_case(if light { "Darkness" } else { "Light" }))
        {
            return Err("Use a native spell definition with exactly the applicable Light or Darkness descriptor; powers and mixed descriptors need their own rules".into());
        }
        Ok((definition.name.clone(), light))
    }

    fn require_light_object(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> Result<(), String> {
        self.light_spell_definition(&request.spell)?;
        if source.trim().is_empty() || source.len() > 4000 {
            return Err("Record the accessible object's identity, touch and illumination source circumstances".into());
        }
        if request.quiescent
            || request.tapestry
            || request.tapestry_targets.is_some()
            || request.spellguard_touch
        {
            return Err("Illumination uses its own native object touch, without storage, tapestry recipients or Spellguard conversion".into());
        }
        if request
            .target
            .as_deref()
            .is_some_and(|target| target != anchor)
        {
            return Err("The casting target must be the selected illumination object".into());
        }
        if d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_none_or(|turn| !turn.own_turn_open)
        {
            return Err(
                "Open the actual own turn before casting and touching the illumination object"
                    .into(),
            );
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", anchor)?;
        let caster = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let object = d
            .class_play
            .scene
            .actors
            .get(anchor)
            .ok_or("Register the illumination object")?;
        if object.body != TargetBody::Object
            || object.dead
            || !object.willing
            || crate::targeting::distance(caster, object) > caster.touch_reach_feet
            || !matches!(object.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err("Require an accessible registered object in actual touch reach with a clear line of effect; contested contact and a creature used as the object are unsupported".into());
        }
        if crate::spirit_form::incorporeal(&d.class_play, "self") {
            return Err("Resolve incorporeal object contact before establishing or dispelling this illumination".into());
        }
        Ok(())
    }

    fn illumination_cast(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.require_light_object(d, request, anchor, source)?;
        let mut request = request.clone();
        request.target = Some(anchor.into());
        let result = self.cast_and_record(d, &request)?;
        if !result.success {
            return Ok(result);
        }
        let charge =
            result.state.combat.tactics.channel.as_ref().ok_or(
                "Successful illumination casting did not establish its native touch charge",
            )?;
        if d.class_play
            .scene
            .cast_effects
            .contains_key(&charge.casting)
            || charge.remaining != 1
            || charge.mode != pcgen_core::tactics::ChargeMode::Touch
        {
            return Err(
                "Illumination requires this casting's new single native touch charge".into(),
            );
        }
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&charge.casting)
            .ok_or("Native illumination casting unavailable")?;
        if !matches!(cast.origin, EffectOrigin::Spell)
            || cast.caster_actor.as_deref().unwrap_or("self") != "self"
            || cast.original_effective_spell_level.is_none()
            || cast.original_resource_spell_level.is_none()
        {
            return Err("Illumination requires a native spell casting with original effective and paid resource levels".into());
        }
        Ok(result)
    }

    /// Cast normally, then use the casting turn's permitted object touch.
    pub fn cast_native_illumination(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        anchor: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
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
            .ok_or("Illumination charge unavailable")?
            .casting
            .clone();
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&casting)
            .ok_or("Illumination casting unavailable")?;
        let level = u64::try_from(cast.caster_level)
            .ok()
            .filter(|value| *value > 0)
            .ok_or("Illumination requires positive caster level")?;
        if cast.prepared_metamagic.contains(&SpellRule::Persistent) {
            return Err(
                "Touch-range illumination cannot receive Persistent Spell through this operation"
                    .into(),
            );
        }
        let per_level = if name.eq_ignore_ascii_case("Deeper Darkness") {
            86400
        } else {
            600
        };
        let duration = level
            .checked_mul(per_level)
            .and_then(|seconds| seconds.checked_mul(u64::from(cast.duration_multiplier)))
            .ok_or("Illumination duration overflow")?;
        let now = result.state.scene.encounter.seconds;
        let expires = now
            .checked_add(duration)
            .ok_or("Illumination expiry overflow")?;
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

    /// Deliberately dispel one opposite-descriptor source; merely overlapping
    /// two illumination areas never enters this transition.
    pub fn cast_light_to_dispel(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        target_casting: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        let (_, light) = self.light_spell_definition(&request.spell)?;
        let target = d
            .class_play
            .scene
            .native_illumination
            .get(target_casting)
            .filter(|effect| {
                effect.ended.is_none() && effect.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or("Choose an active native illumination source")?;
        let target_spell = d
            .class_play
            .scene
            .cast_effects
            .get(target_casting)
            .ok_or("Original illumination casting unavailable")?;
        let (_, target_light) = self.light_spell_definition(&target_spell.spell)?;
        if target_light == light {
            return Err("A light/darkness dispel requires opposing descriptors".into());
        }
        if !matches!(target_spell.origin, EffectOrigin::Spell) {
            return Err(
                "Opposing spell-like illumination needs its own spell-level and dispelling rules"
                    .into(),
            );
        }
        let target_level=target_spell.original_effective_spell_level.ok_or("Original opposing effective spell level missing; slot cost or current class level cannot replace it")?;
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
            .ok_or("New dispelling charge unavailable")?
            .casting
            .clone();
        let cast = result
            .state
            .scene
            .cast_effects
            .get(&counter_casting)
            .ok_or("New dispelling spell unavailable")?;
        let effective_level = cast
            .original_effective_spell_level
            .ok_or("Original dispelling effective level unavailable")?;
        let mut context = d.clone();
        context.class_play = result.state.clone();
        let aura_bonus = u32::from(
            crate::divine_mind::basic_aura_bonus(
                &context,
                "self",
                DivineMindAura::LightAndDarkness,
            ) > 0,
        );
        let countering_level = effective_level
            .checked_add(aura_bonus)
            .ok_or("Countering spell level overflow")?;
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

    pub fn dismiss_native_illumination(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err("Record the actual illumination dismissal and source".into());
        }
        let effect = d
            .class_play
            .scene
            .native_illumination
            .get(casting)
            .filter(|effect| {
                effect.ended.is_none() && effect.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or("No active native illumination to dismiss")?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Original illumination casting unavailable")?;
        self.light_spell_definition(&cast.spell)?;
        if cast.caster_actor.as_deref().unwrap_or("self") != "self"
            || !matches!(cast.origin, EffectOrigin::Spell)
        {
            return Err("Only the original native caster may dismiss this illumination".into());
        }
        if d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_none_or(|turn| !turn.own_turn_open)
        {
            return Err("Open the actual own turn before dismissing illumination".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let silent = cast.prepared_metamagic.contains(&SpellRule::Silent);
        let dismissal = pcgen_core::magic::SpellProfile {
            verbal: Some(!silent),
            somatic: Some(silent),
            material_or_focus: Some(false),
            ..Default::default()
        };
        crate::spell_components::require_physical_components(d, &dismissal, &[])?;
        // Dismissal must be within the original spell's range, here touch.
        let caster = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let object = d
            .class_play
            .scene
            .actors
            .get(&effect.anchor)
            .ok_or("Register the illuminated object")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &effect.anchor)?;
        if crate::targeting::distance(caster, object) > caster.touch_reach_feet {
            return Err("A dismissible touch-range illumination must be within its original caster's touch range".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        end_source_target(
            &mut state,
            casting,
            &effect.anchor,
            &format!("Original caster dismissed illumination: {source}"),
        );
        crate::feature_resolution::finish(state,true,vec![format!("Illumination {casting} dismissed by its original caster using one standard action and {}; original duration, spell use and other illumination sources unchanged. Source: {source}",if silent {"a dismissal gesture"} else {"dismissal words"})])
    }
}
