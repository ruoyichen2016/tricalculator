//! Read-only `ClassPlay` / `CharacterDraft` queries (arcane).

pub mod hexblade {
    use crate::CharacterDraft;

    pub fn curse_penalty(state: &pcgen_core::class_play::ClassPlay, target: &str) -> i32 {
        state
            .arcane
            .hexblade_curses
            .iter()
            .filter(|curse| curse.target == target && curse.expires > state.scene.encounter.seconds)
            .map(|curse| curse.penalty as i32)
            .max()
            .unwrap_or(0)
    }

    pub fn active(d: &CharacterDraft) -> bool {
        d.level_in_class("Hexblade") > 0
            && d.class_play.arcane.hexblade_fall.is_none()
            && [
                "ln",
                "le",
                "n",
                "tn",
                "ne",
                "cn",
                "ce",
                "lawful neutral",
                "lawful evil",
                "neutral",
                "true neutral",
                "neutral evil",
                "chaotic neutral",
                "chaotic evil",
            ]
            .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
    }
}

pub mod hexblade_familiar {

    pub fn ordinary_profile_active(
        state: &pcgen_core::class_play::ClassPlay,
        target: &str,
    ) -> bool {
        let Some(profile) = state.companions.ordinary_familiar_health.get(target) else {
            return false;
        };
        !profile.source.trim().is_empty()
            && state
                .combat
                .tactics
                .encounter_familiars
                .get(target)
                .is_some_and(|(master, source)| {
                    master == &profile.master && master != target && !source.trim().is_empty()
                })
            && state.scene.actors.get(target).is_some_and(|actor| {
                actor.body == pcgen_core::class_play::TargetBody::Living
                    && actor.creature_type.eq_ignore_ascii_case("magical beast")
            })
    }

    pub fn alertness_active(state: &pcgen_core::class_play::ClassPlay, master: &str) -> bool {
        let Some(owner) = state.scene.actors.get(master) else {
            return false;
        };
        state
            .combat
            .tactics
            .encounter_familiars
            .iter()
            .any(|(target, (recorded_master, _))| {
                recorded_master == master
                    && ordinary_profile_active(state, target)
                    && state.scene.actors.get(target).is_some_and(|familiar| {
                        !familiar.dead
                            && matches!(
                                familiar.path,
                                pcgen_core::class_play::TargetPath::Clear
                                    | pcgen_core::class_play::TargetPath::Obscured
                            )
                            && crate::play_queries::monk_actions::actor_plane(state, target)
                                == crate::play_queries::monk_actions::actor_plane(state, master)
                            && crate::play_queries::targeting::distance(owner, familiar)
                                <= owner.touch_reach_feet
                    })
            })
    }
}

pub mod spellthief {
    use crate::CharacterDraft;

    pub fn cursed_blow_penalty(state: &pcgen_core::class_play::ClassPlay, target: &str) -> i32 {
        state
            .martial_stealth
            .cursed_blow_effects
            .iter()
            .filter(|effect| {
                effect.target == target && effect.expires > state.scene.encounter.seconds
            })
            .map(|effect| effect.penalty as i32)
            .max()
            .unwrap_or(0)
    }

    pub fn sneak_attack_dice(d: &CharacterDraft) -> u32 {
        let level = d.level_in_class("Spellthief").min(20);
        if level == 0 {
            0
        } else if d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        {
            1
        } else {
            let base = 1 + (level - 1) / 4;
            base - u32::from(
                level >= 5
                    && d.spellthief_substitutions
                        .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::CursedBlow),
            )
        }
    }

    /// Dragon 353 removes these skills only from the Spellthief contribution.
    pub fn trickster_removes_class_skill(d: &CharacterDraft, class: &str, skill: &str) -> bool {
        class.eq_ignore_ascii_case("Spellthief")
            && d.spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
            && [
                "Appraise",
                "Bluff",
                "Disable Device",
                "Escape Artist",
                "Hide",
                "Jump",
                "Move Silently",
                "Open Lock",
                "Search",
                "Swim",
                "Tumble",
            ]
            .iter()
            .any(|name| skill.trim().eq_ignore_ascii_case(name))
    }

    pub fn spellskill_bonuses(d: &CharacterDraft) -> Vec<crate::effects::TypedBonus> {
        use pcgen_core::spelltheft::SpellthiefSubstitution;
        if !d
            .spellthief_substitutions
            .contains(&SpellthiefSubstitution::Spellskill)
            || d.spellthief_substitutions
                .iter()
                .any(|option| option.conflicts_with(SpellthiefSubstitution::Spellskill))
        {
            return Vec::new();
        }
        let Some(effect) = d
            .class_play
            .martial_stealth
            .spellskill
            .as_ref()
            .filter(|effect| {
                effect.expires > d.class_play.scene.encounter.seconds
                    && !effect.suppressed()
                    && d.level_in_class("Spellthief") >= effect.pair.minimum_level()
            })
        else {
            return Vec::new();
        };
        effect
            .pair
            .skills()
            .into_iter()
            .map(|skill| crate::effects::TypedBonus {
                target: format!("SKILL.{skill}"),
                value: effect.bonus.min(i32::MAX as u32) as i32,
                bonus_type: Some("Enhancement".into()),
                stack_key: None,
                source: Some("Spellthief: Spellskill".into()),
            })
            .collect()
    }

    impl crate::Engine {
        /// Dragon 353 p.85: preserve the Spellthief track identity while using
        /// Bard daily/known capacities. This alone does not enable selection.
        pub fn spellthief_casting_projection(
            &self,
            d: &CharacterDraft,
            base: &pcgen_core::ClassDefinition,
        ) -> crate::EngineResult<Option<pcgen_core::ClassDefinition>> {
            use crate::EngineError;
            use pcgen_core::spelltheft::SpellthiefSubstitution;
            if !base.id.eq_ignore_ascii_case("Spellthief")
                || !d
                    .spellthief_substitutions
                    .contains(&SpellthiefSubstitution::Trickster)
            {
                return Ok(None);
            }
            if d.spellthief_substitutions
                .iter()
                .any(|other| other.conflicts_with(SpellthiefSubstitution::Trickster))
            {
                return Err(EngineError::rule_failure(
                    "Trickster conflicts with an acquired Spellthief substitution",
                ));
            }
            let bard = self
                .pack()
                .classes
                .values()
                .find(|class| class.id.eq_ignore_ascii_case("Bard"))
                .ok_or_else(|| {
                    EngineError::rule_data("Trickster requires the native Bard casting progression")
                })?;
            if (1..=20).any(|level| {
                !bard.spell_slots.contains_key(&level) || !bard.spells_known.contains_key(&level)
            }) {
                return Err(EngineError::rule_data(
                    "Trickster requires Bard daily and known spell capacities at every class level 1 through 20",
                ));
            }
            let mut projected = base.clone();
            projected.spell_slots = bard.spell_slots.clone();
            projected.spells_known = bard.spells_known.clone();
            Ok(Some(projected))
        }
    }
}

pub mod warlock {

    pub fn valid_energy_choices(energies: &[pcgen_core::magic::Energy; 2]) -> bool {
        use pcgen_core::magic::Energy;
        energies[0] != energies[1]
            && energies.iter().all(|energy| {
                matches!(
                    energy,
                    Energy::Acid
                        | Energy::Cold
                        | Energy::Electricity
                        | Energy::Fire
                        | Energy::Sonic
                )
            })
    }
}

pub mod warlock_skill_invocations {
    use crate::CharacterDraft;

    pub fn effective_invocation_level(d: &CharacterDraft) -> u32 {
        d.level_in_class("Warlock").saturating_sub(
            crate::play_queries::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        )
    }

    pub fn skills(name: &str) -> Option<&'static [&'static str]> {
        match name {
            "Beguiling Influence" => Some(&["Bluff", "Diplomacy", "Intimidate"]),
            "Leaps and Bounds" => Some(&["Balance", "Jump", "Tumble"]),
            _ => None,
        }
    }

    pub fn active(d: &CharacterDraft, name: &str) -> bool {
        !d.class_play.combat.tactics.warlock_invocations_suppressed
            && d.class_play
                .combat
                .tactics
                .warlock_skill_invocations
                .get(name)
                .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
    }

    pub fn walk_unseen_active(state: &pcgen_core::class_play::ClassPlay) -> bool {
        !state.combat.tactics.warlock_invocations_suppressed
            && state
                .combat
                .tactics
                .warlock_skill_invocations
                .get("Walk Unseen")
                .is_some_and(|effect| effect.expires > state.scene.encounter.seconds)
    }

    pub fn vision_modes(d: &CharacterDraft) -> Vec<String> {
        let mut modes = vec![];
        if active(d, "Devil's Sight") {
            modes.push(
                "Devil's Sight (normal sight in ordinary and magical darkness, 30 feet)".into(),
            );
        }
        if active(d, "See the Unseen") {
            modes.extend([
                "See Invisibility (See the Unseen)".into(),
                "Darkvision (60 feet)".into(),
            ]);
        }
        if active(d, "Voidsense") {
            modes.push("Blindsense (30 feet)".into());
        }
        modes
    }

    pub fn bonuses(d: &CharacterDraft, charisma: i32) -> Vec<crate::effects::TypedBonus> {
        if d.class_play.combat.tactics.warlock_invocations_suppressed {
            return vec![];
        }
        let mut result = vec![];
        for (name, effect) in &d.class_play.combat.tactics.warlock_skill_invocations {
            if effect.expires <= d.class_play.scene.encounter.seconds {
                continue;
            }
            if name == "Spiderwalk" {
                result.push(crate::effects::TypedBonus {
                    target: "SKILL.Climb".into(),
                    value: 8,
                    bonus_type: Some("Racial".into()),
                    stack_key: None,
                    source: Some("Invocation: Spiderwalk".into()),
                });
            }
            if name == "Dark One's Own Luck" {
                let save = match effect.save {
                    Some(pcgen_core::magic::SaveKind::Fortitude) => Some("Fortitude"),
                    Some(pcgen_core::magic::SaveKind::Reflex) => Some("Reflex"),
                    Some(pcgen_core::magic::SaveKind::Will) => Some("Will"),
                    _ => None,
                };
                if let Some(save) = save {
                    let value = (charisma - 10)
                        .div_euclid(2)
                        .max(0)
                        .min(effective_invocation_level(d).min(i32::MAX as u32) as i32);
                    result.push(crate::effects::TypedBonus {
                        target: format!("SAVE.{save}"),
                        value,
                        bonus_type: Some("Luck".into()),
                        stack_key: None,
                        source: Some("Invocation: Dark One's Own Luck".into()),
                    });
                }
            }
            for skill in skills(name).unwrap_or(&[]) {
                result.push(crate::effects::TypedBonus {
                    target: format!("SKILL.{skill}"),
                    value: 6,
                    bonus_type: None,
                    stack_key: Some(format!("native_invocation_{name}")),
                    source: Some(format!("Invocation: {name}")),
                });
            }
        }
        result
    }
}
