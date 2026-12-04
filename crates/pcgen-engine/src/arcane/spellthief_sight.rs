//! CAd p.17 Arcane Sight; spell inherited information, no concentration duration.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::TargetPath,
    tactics::{DetectMagicAura, SpellthiefArcaneSight},
};
fn require_sight(d: &CharacterDraft, suppressed: bool) -> Result<(), String> {
    if suppressed
        || !d
            .class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .as_ref()
            .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
    {
        return Err("No active unsuppressed Arcane Sight".into());
    }
    let actor = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or("Register self")?;
    if actor.dead
        || actor.unconscious
        || ["blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
    {
        return Err("The spellthief cannot see".into());
    }
    Ok(())
}
impl Engine {
    pub fn focus_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        target: &str,
        standard_available: bool,
        actually_visible: bool,
        suppressed: bool,
        capabilities: &pcgen_core::tactics::ArcaneSightCreatureFacts,
    ) -> Result<PlayResult, String> {
        require_sight(d, suppressed)?;
        crate::monk_actions::require_action_available(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::combat::require_attention(d)?;
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(
                "Rage prevents the concentration required to focus Arcane Sight on a creature"
                    .into(),
            );
        }
        if !standard_available || !actually_visible || crate::bard::fascinated(d, "self") {
            return Err("Creature focus requires an available standard action and a creature actually visible to the observer's current senses".into());
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the observed creature")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if actor.body == pcgen_core::class_play::TargetBody::Object
            || actor.dead
            || crate::targeting::distance(observer, actor) > 120
            || !matches!(actor.path, TargetPath::Clear | TargetPath::TransparentSolid)
        {
            return Err("Focus requires a living or undead/construct creature in sight within 120 feet, not a corpse or object".into());
        }
        if capabilities.source.trim().is_empty() || capabilities.source.len() > 4000 {
            return Err("Supply the actual creature capability/remaining-use source".into());
        }
        for (has, available) in [
            (
                capabilities.has_arcane_casting,
                capabilities.available_arcane_level,
            ),
            (
                capabilities.has_divine_casting,
                capabilities.available_divine_level,
            ),
            (
                capabilities.has_spell_like_abilities,
                capabilities.available_spell_like_level,
            ),
        ] {
            if available.is_some_and(|level| level > 20) || !has && available.is_some() {
                return Err("An available spell level requires the corresponding capability; levels must be bounded 0-20".into());
            }
        }
        let arcane = capabilities.has_arcane_casting || capabilities.has_spell_like_abilities;
        let divine = capabilities.has_divine_casting;
        let highest = [
            capabilities.available_arcane_level,
            capabilities.available_divine_level,
            capabilities.available_spell_like_level,
        ]
        .into_iter()
        .flatten()
        .max();
        let power = highest
            .map(|level| crate::spellthief_detection::original_strength(Some(level), None))
            .transpose()?;
        let power = power
            .map(crate::spellthief_detection::name)
            .unwrap_or("none currently available");
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        crate::feature_resolution::finish(state,true,vec![format!("Arcane Sight standard-action focus on {target}: spellcasting/spell-like capability present {}; arcane signature {arcane}; divine signature {divine}; strongest currently available spell or SLA aura {power}.",arcane||divine),
            "Spell-like abilities register as arcane and are not separately identified by this report. Exhausted resources do not become available through observation. No spell names, learned list, metamagic choices or permission to cast/steal are granted. Current availability and exceptional sensory access remain source-bound GM facts.".into()])
    }
    pub fn start_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        own_action: bool,
        swift_available: bool,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        if d.class_play.scene.encounter.rage.is_some() {
            return Err("Rage prevents the concentration required to activate Arcane Sight".into());
        }
        let level = d.level_in_class("Spellthief");
        let now = d.class_play.scene.encounter.seconds;
        if level < 9
            || !own_action
            || !swift_available
            || suppressed
            || d.class_play.combat.tactics.reactive_actions.is_none()
                && (d.class_play.combat.tactics.spellthief_next_swift > now
                    || d.class_play.combat.tactics.ninja_next_swift > now)
        {
            return Err("Arcane Sight requires Spellthief 9, an available own-turn swift action and unsuppressed SLA".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The spellthief cannot activate Arcane Sight".into());
        }
        if d.class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .is_some()
        {
            return Err("End the previous Arcane Sight first".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let cap = (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10)
            .div_euclid(2)
            .max(1) as u32;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("spellthief_arcane_sight")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err("No daily Spellthief Arcane Sight uses remain".into());
        }
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(level).map_err(|_| "Arcane Sight caster level overflow")?,
        )?)
        .map_err(|_| "Invalid Arcane Sight caster level")?;
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .daily
            .insert("spellthief_arcane_sight".into(), spent + 1);
        if state.combat.tactics.reactive_actions.is_some() {
            crate::reactive_actions::spend_swift(&mut state)?;
        }
        state.combat.tactics.spellthief_next_swift = now.checked_add(6).ok_or("Time overflow")?;
        crate::concentration::end_detection_concentration(&mut state);
        let mut facts = vec![format!(
            "Arcane Sight swift-action attempt: daily use {}/{cap} spent.",
            spent + 1
        )];
        if !self.resolve_grappled_casting_check(d, &mut state, 3, &mut facts)? {
            return crate::feature_resolution::finish(state, false, facts);
        }
        state.combat.tactics.spellthief_arcane_sight = Some(SpellthiefArcaneSight {
            caster_level,
            expires: now
                .checked_add(u64::from(caster_level) * 60)
                .ok_or("Time overflow")?,
            school_results: Default::default(),
        });
        facts.push(format!("Arcane Sight: caster level {caster_level} including Hamper Magic, duration {caster_level} minutes. Eyes glow blue; no continuing concentration and no spell slots/components."));
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn scan_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        auras: &[DetectMagicAura],
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        require_sight(d, suppressed)?;
        if auras.len() > 1000 {
            return Err("Supply at most 1000 visible aura facts".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let mut ids = std::collections::BTreeSet::new();
        for aura in auras {
            if !ids.insert(&aura.id) {
                return Err("Duplicate aura identity".into());
            }
            if aura.distance_feet > 120 || !aura.in_line_of_sight {
                continue;
            }
            let power =
                if let Some(residual) = state.combat.tactics.lingering_magic_auras.get(&aura.id) {
                    if residual.expires <= state.scene.encounter.seconds {
                        continue;
                    }
                    0
                } else {
                    crate::spellthief_detection::strength(aura)?
                };
            facts.push(format!(
                "Aura {} at {}: {}.",
                aura.id,
                aura.source,
                crate::spellthief_detection::name(power)
            ));
            let effect = state
                .combat
                .tactics
                .spellthief_arcane_sight
                .as_mut()
                .ok_or("Arcane Sight unavailable")?;
            if let Some(die) = aura.spellcraft_die {
                if power == 0 {
                    return Err(
                        "Residual school identification requires separate adjudication".into(),
                    );
                }
                if effect.school_results.contains_key(&aura.id) {
                    return Err(
                        "School identification has already been checked for this aura in this use"
                            .into(),
                    );
                }
                let dc = 15
                    + if let Some(level) = aura.spell_level {
                        i64::from(level)
                    } else {
                        i64::from(
                            aura.item_caster_level
                                .ok_or("Aura caster level unavailable")?,
                        ) / 2
                    };
                let total = self.skill_check_total(d, "Spellcraft", Some(die), true)?;
                effect.school_results.insert(
                    aura.id.clone(),
                    if total >= dc {
                        Some(aura.school.clone())
                    } else {
                        None
                    },
                );
            }
            if let Some(result) = effect.school_results.get(&aura.id) {
                facts.push(format!(
                    "Aura {} school: {}.",
                    aura.id,
                    result.as_deref().unwrap_or("unknown")
                ));
            }
        }
        if facts.is_empty() {
            facts.push("No registered visible aura within 120 feet.".into());
        }
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn end_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        standard_available: bool,
    ) -> Result<PlayResult, String> {
        let effect = d
            .class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .as_ref()
            .ok_or("No Arcane Sight")?;
        let active = effect.expires > d.class_play.scene.encounter.seconds;
        if active {
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
            if !crate::dragon_aura::conscious_source(&d.class_play) {
                return Err("A conscious actor is required to dismiss Arcane Sight".into());
            }
            if !standard_available {
                return Err("Early Arcane Sight dismissal requires a standard action".into());
            }
        }
        let mut state = d.class_play.clone();
        if active {
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        state.combat.tactics.spellthief_arcane_sight = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec![if active {
                "Dismissed Arcane Sight with one standard action; daily expenditure retained."
                    .into()
            } else {
                "Expired Arcane Sight record cleared without an action; daily expenditure retained."
                    .into()
            }],
        )
    }
}
