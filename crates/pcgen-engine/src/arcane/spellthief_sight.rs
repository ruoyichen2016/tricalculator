//! CAd p.17 Arcane Sight; spell inherited information, no concentration duration.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::TargetPath,
    tactics::{DetectMagicAura, SpellthiefArcaneSight},
};

fn require_sight(d: &CharacterDraft, suppressed: bool) -> EngineResult<()> {
    if suppressed
        || !d
            .class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .as_ref()
            .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
    {
        return Err(EngineError::rule_failure(
            "No active unsuppressed Arcane Sight",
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
        || ["blind", "blinded"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
    {
        return Err(EngineError::rule_failure("The spellthief cannot see"));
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
    ) -> EngineResult<PlayResult> {
        require_sight(d, suppressed)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure(
                "Rage prevents the concentration required to focus Arcane Sight on a creature",
            ));
        }
        if !standard_available || !actually_visible || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "Creature focus requires an available standard action and a creature actually visible to the observer's current senses",
            ));
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the observed creature"))?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if actor.body == pcgen_core::class_play::TargetBody::Object
            || actor.dead
            || crate::targeting::distance(observer, actor) > 120
            || !matches!(actor.path, TargetPath::Clear | TargetPath::TransparentSolid)
        {
            return Err(EngineError::rule_failure(
                "Focus requires a living or undead/construct creature in sight within 120 feet, not a corpse or object",
            ));
        }
        if capabilities.source.trim().is_empty() || capabilities.source.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Supply the actual creature capability/remaining-use source",
            ));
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
                return Err(EngineError::invalid_input(
                    "An available spell level requires the corresponding capability; levels must be bounded 0-20",
                ));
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
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![
                format!(
                    "Arcane Sight standard-action focus on {target}: spellcasting/spell-like capability present {}; arcane signature {arcane}; divine signature {divine}; strongest currently available spell or SLA aura {power}.",
                    arcane || divine
                ),
                "Spell-like abilities register as arcane and are not separately identified by this report. Exhausted resources do not become available through observation. No spell names, learned list, metamagic choices or permission to cast/steal are granted. Current availability and exceptional sensory access remain source-bound GM facts.".into(),
            ],
        )
    }

    pub fn start_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        own_action: bool,
        swift_available: bool,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure(
                "Rage prevents the concentration required to activate Arcane Sight",
            ));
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
            return Err(EngineError::rule_failure(
                "Arcane Sight requires Spellthief 9, an available own-turn swift action and unsuppressed SLA",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "The spellthief cannot activate Arcane Sight",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "End the previous Arcane Sight first",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cap = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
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
            return Err(EngineError::rule_failure(
                "No daily Spellthief Arcane Sight uses remain",
            ));
        }
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(level)
                .map_err(|_| EngineError::overflow("Arcane Sight caster level overflow"))?,
        )?)
        .map_err(|_| EngineError::rule_failure("Invalid Arcane Sight caster level"))?;
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .daily
            .insert("spellthief_arcane_sight".into(), spent + 1);
        if state.combat.tactics.reactive_actions.is_some() {
            crate::reactive_actions::spend_swift(&mut state).map_err(EngineError::from_legacy)?;
        }
        state.combat.tactics.spellthief_next_swift = now
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        crate::concentration::end_detection_concentration(&mut state);
        let mut facts = vec![format!(
            "Arcane Sight swift-action attempt: daily use {}/{cap} spent.",
            spent + 1
        )];
        if !self.resolve_grappled_casting_check(d, &mut state, 3, &mut facts)? {
            return crate::primitives::sla::finish_checked(state, false, facts);
        }
        state.combat.tactics.spellthief_arcane_sight = Some(SpellthiefArcaneSight {
            caster_level,
            expires: now
                .checked_add(u64::from(caster_level) * 60)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?,
            school_results: Default::default(),
        });
        facts.push(format!(
            "Arcane Sight: caster level {caster_level} including Hamper Magic, duration {caster_level} minutes. Eyes glow blue; no continuing concentration and no spell slots/components."
        ));
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn scan_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        auras: &[DetectMagicAura],
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        require_sight(d, suppressed)?;
        if auras.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply at most 1000 visible aura facts",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let mut ids = std::collections::BTreeSet::new();
        for aura in auras {
            if !ids.insert(&aura.id) {
                return Err(EngineError::invalid_input("Duplicate aura identity"));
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
                .ok_or_else(|| EngineError::rule_failure("Arcane Sight unavailable"))?;
            if let Some(die) = aura.spellcraft_die {
                if power == 0 {
                    return Err(EngineError::needs_ruling(
                        "Residual school identification requires separate adjudication",
                    ));
                }
                if effect.school_results.contains_key(&aura.id) {
                    return Err(EngineError::rule_failure(
                        "School identification has already been checked for this aura in this use",
                    ));
                }
                let dc = 15
                    + if let Some(level) = aura.spell_level {
                        i64::from(level)
                    } else {
                        i64::from(aura.item_caster_level.ok_or_else(|| {
                            EngineError::missing_evidence("Aura caster level unavailable")
                        })?) / 2
                    };
                let total = self
                    .skill_check_total(d, "Spellcraft", Some(die), true)
                    .map_err(EngineError::from_legacy)?;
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
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn end_spellthief_arcane_sight(
        &self,
        d: &CharacterDraft,
        standard_available: bool,
    ) -> EngineResult<PlayResult> {
        let effect = d
            .class_play
            .combat
            .tactics
            .spellthief_arcane_sight
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No Arcane Sight"))?;
        let active = effect.expires > d.class_play.scene.encounter.seconds;
        if active {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
            crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
            if !crate::dragon_aura::conscious_source(&d.class_play) {
                return Err(EngineError::rule_failure(
                    "A conscious actor is required to dismiss Arcane Sight",
                ));
            }
            if !standard_available {
                return Err(EngineError::rule_failure(
                    "Early Arcane Sight dismissal requires a standard action",
                ));
            }
        }
        let mut state = d.class_play.clone();
        if active {
            crate::reactive_actions::spend_standard_action(&mut state)
                .map_err(EngineError::from_legacy)?;
        }
        state.combat.tactics.spellthief_arcane_sight = None;
        crate::primitives::sla::finish_checked(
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
