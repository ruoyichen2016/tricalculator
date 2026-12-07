//! Read-only `ClassPlay` / `CharacterDraft` queries (draconic).

pub mod dragon_adaptation {
    use crate::CharacterDraft;
    use pcgen_core::dragon_aura::{DraconicAdaptation, DraconicAdaptationEffect};

    pub fn active(d: &CharacterDraft, adaptation: DraconicAdaptation) -> bool {
        active_for(d, "self", adaptation)
    }

    pub fn active_for(d: &CharacterDraft, target: &str, adaptation: DraconicAdaptation) -> bool {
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

    pub fn magic_suppressed(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
        target == "self" && state.draconic.draconic_adaptation_magic_suppressed
            || state
                .draconic
                .draconic_adaptation_suppression_sources
                .get(target)
                .is_some_and(|sources| !sources.is_empty())
    }

    pub fn ongoing(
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
                            !source.sharing_rescinded
                                && source.expires > state.scene.encounter.seconds
                        })
            })
    }
}

pub mod dragon_aura {
    use crate::CharacterDraft;
    use pcgen_core::{
        class_play::{ClassPlay, TargetPath},
        dragon_aura::DraconicAura,
        CompiledRulePack,
    };

    pub fn compatible_totem(pack: &CompiledRulePack, d: &CharacterDraft) -> bool {
        let Some(magic) = crate::magic::class_magic(pack, "Dragon Shaman") else {
            return false;
        };
        magic
            .choices
            .iter()
            .find(|rule| rule.options.iter().any(|option| option.breath.is_some()))
            .and_then(|rule| {
                d.choices
                    .get(&rule.key)
                    .and_then(|chosen| rule.options.iter().find(|option| option.value == *chosen))
            })
            .is_some_and(|option| {
                option.alignments.is_empty()
                    || option
                        .alignments
                        .iter()
                        .any(|alignment| alignment.eq_ignore_ascii_case(&d.alignment))
            })
    }

    pub fn body_immune(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::class_play::BodyImmunity,
    ) -> bool {
        target == "self"
            && d.level_in_class("Dragon Shaman") >= 4
            && compatible_totem(pack, d)
            && matches!(
                kind,
                pcgen_core::class_play::BodyImmunity::Sleep
                    | pcgen_core::class_play::BodyImmunity::Paralysis
            )
    }

    pub fn conscious_source(state: &ClassPlay) -> bool {
        state
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
            && state
                .scene
                .health
                .get("self")
                .is_none_or(|hp| hp.current >= 0)
            && !["unconscious", "sleeping", "asleep"]
                .iter()
                .any(|name| crate::play_queries::combat::condition(state, "self", name))
    }

    pub fn adaptation(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
    ) -> Option<pcgen_core::dragon_aura::DraconicAdaptation> {
        use pcgen_core::dragon_aura::DraconicAdaptation::*;
        if d.level_in_class("Dragon Shaman") < 3 || !compatible_totem(pack, d) {
            return None;
        }
        let magic = crate::magic::class_magic(pack, "Dragon Shaman")?;
        let totem = magic.choices.iter().find_map(|rule| {
            rule.options.iter().find(|option| {
                d.choices.get(&rule.key) == Some(&option.value) && option.breath.is_some()
            })
        })?;
        match totem.value.to_ascii_lowercase().as_str() {
            "black" | "bronze" | "gold" | "green" => Some(UnderwaterBreathing),
            "blue" => Some(Ventriloquism),
            "brass" => Some(EndureElements),
            "copper" => Some(SpiderClimb),
            "silver" => Some(FeatherFall),
            "red" => Some(RedSkillBonus),
            "white" => Some(IceWalking),
            _ => None,
        }
    }

    pub fn bonus(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
        target: &str,
        aura: DraconicAura,
    ) -> u32 {
        let level = d.level_in_class("Dragon Shaman");
        if level == 0
            || d.class_play.draconic.draconic_aura != Some(aura)
            || !d.draconic_auras.contains(&aura)
            || !compatible_totem(pack, d)
        {
            return 0;
        }
        let Some(origin) = d.class_play.scene.actors.get("self") else {
            return 0;
        };
        let Some(recipient) = d.class_play.scene.actors.get(target) else {
            return 0;
        };
        if !conscious_source(&d.class_play) || recipient.dead {
            return 0;
        }
        if target != "self"
            && (!recipient.allied
                || crate::play_queries::targeting::distance(origin, recipient) > 30
                || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::play_queries::monk_actions::actor_plane(&d.class_play, "self")
                    != crate::play_queries::monk_actions::actor_plane(&d.class_play, target))
        {
            return 0;
        }
        (1 + level / 5).min(5)
    }

    pub fn skill_bonuses(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
    ) -> Vec<crate::effects::TypedBonus> {
        let mut bonuses = Vec::new();
        if crate::play_queries::dragon_adaptation::active(
            d,
            pcgen_core::dragon_aura::DraconicAdaptation::SpiderClimb,
        ) {
            bonuses.push(crate::effects::TypedBonus {
                target: "SKILL.Climb".into(),
                value: 8,
                bonus_type: Some("Racial".into()),
                stack_key: None,
                source: Some("Draconic Adaptation: Spider Climb".into()),
            });
        }
        if adaptation(pack, d) == Some(pcgen_core::dragon_aura::DraconicAdaptation::RedSkillBonus) {
            for skill in ["Appraise", "Search"] {
                bonuses.push(crate::effects::TypedBonus {
                    target: format!("SKILL.{skill}"),
                    value: 5,
                    bonus_type: Some("Competence".into()),
                    stack_key: None,
                    source: Some("Draconic Adaptation: Red Skill Bonus".into()),
                });
            }
        }
        for (aura, targets) in [
            (
                DraconicAura::Presence,
                vec!["SKILL.Bluff", "SKILL.Diplomacy", "SKILL.Intimidate"],
            ),
            (
                DraconicAura::Senses,
                vec!["SKILL.Listen", "SKILL.Spot", "INITIATIVE"],
            ),
        ] {
            let value = bonus(pack, d, "self", aura) as i32;
            if value > 0 {
                bonuses.extend(
                    targets
                        .into_iter()
                        .map(|target| crate::effects::TypedBonus {
                            target: target.into(),
                            value,
                            bonus_type: None,
                            stack_key: None,
                            source: Some(format!("Draconic Aura: {aura:?}")),
                        }),
                );
            }
        }
        bonuses
    }
}

pub mod dragon_vitality {
    use crate::{CharacterDraft, EngineError, EngineResult};

    pub fn flight_from_features_checked(
        d: &CharacterDraft,
        features: &[crate::play_queries::class_features::ResolvedClassFeature],
    ) -> EngineResult<pcgen_core::movement::DraconicFlight> {
        use pcgen_core::movement::{DraconicFlight, LoadCategory};
        let wings = features
            .iter()
            .find(|feature| feature.class_id == "Dragon Shaman" && feature.name == "Draconic Wings")
            .ok_or_else(|| EngineError::rule_failure("Acquire Draconic Wings first"))?;
        let load = d
            .class_play
            .combat
            .land_movement
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence("Record carried load before deriving winged flight")
            })?
            .load;
        let blocked = matches!(load, LoadCategory::Heavy | LoadCategory::Overloaded);
        let speed = if blocked {
            0
        } else {
            u32::try_from(
                *wings
                    .values
                    .get(if load == LoadCategory::Medium {
                        "medium_load_speed_feet"
                    } else {
                        "speed_feet"
                    })
                    .ok_or_else(|| EngineError::rule_data("Draconic wing speed unavailable"))?,
            )
            .map_err(|_| EngineError::invalid_input("Invalid draconic wing speed"))?
        };
        Ok(DraconicFlight {
            speed_feet: speed,
            good_maneuverability: true,
            heavy_load_prevents_flight: blocked,
        })
    }

    pub fn flight_from_features(
        d: &CharacterDraft,
        features: &[crate::play_queries::class_features::ResolvedClassFeature],
    ) -> crate::EngineResult<pcgen_core::movement::DraconicFlight> {
        flight_from_features_checked(d, features)
    }
}
