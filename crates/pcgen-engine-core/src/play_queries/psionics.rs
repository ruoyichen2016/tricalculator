//! Read-only `ClassPlay` / `CharacterDraft` queries (psionics).

pub mod ardent {
    use crate::CharacterDraft;
    use pcgen_core::ardent::{ArdentMantle, MANTLE_LEVELS};

    pub fn mantle_granted(d: &CharacterDraft, name: &str) -> bool {
        granted_mantle(d, name).is_some()
    }

    pub fn granted_mantle<'a>(d: &'a CharacterDraft, name: &str) -> Option<&'a ArdentMantle> {
        granted_mantle_acquisition(d, name).map(|(_, record)| record)
    }

    pub fn granted_mantle_acquisition<'a>(
        d: &'a CharacterDraft,
        name: &str,
    ) -> Option<(u32, &'a ArdentMantle)> {
        d.ardent_mantles
            .iter()
            .find(|(slot, record)| {
                **slot > 0
                    && MANTLE_LEVELS.get(slot.saturating_sub(1) as usize)
                        == Some(&record.acquisition_class_level)
                    && d.level_in_class("Ardent") >= record.acquisition_class_level
                    && record.character_level <= d.total_level()
                    && d.ardent_learning
                        .get(&record.acquisition_class_level)
                        .is_some_and(|learning| {
                            learning.class_level == record.acquisition_class_level
                                && learning.character_level == record.character_level
                                && learning.character_level >= learning.class_level
                        })
                    && record.mantle.eq_ignore_ascii_case(name)
            })
            .map(|(slot, record)| (*slot, record))
    }
}

pub mod divine_mind {
    use crate::CharacterDraft;

    pub fn active(d: &CharacterDraft) -> bool {
        d.level_in_class("Divine Mind") > 0 && d.class_play.psionics.divine_mind_fall.is_none()
    }

    pub fn mental_power_pp_modifier(d: &CharacterDraft) -> i32 {
        i32::from(mantle_granted(d, "Mental Power"))
    }

    pub fn magic_mantle_class_skill(d: &CharacterDraft) -> bool {
        crate::play_queries::mantle_access::acquired(d, "Magic")
    }

    pub fn elements_mantle_acquired(d: &CharacterDraft) -> bool {
        crate::play_queries::mantle_access::acquired(d, "Elements")
    }

    pub fn focused_mantle_element(d: &CharacterDraft) -> Option<pcgen_core::magic::MantleElement> {
        if elements_mantle_acquired(d) && crate::play_queries::psionic_focus::focused(&d.class_play)
        {
            d.class_play
                .psionics
                .psionic_focus
                .as_ref()
                .and_then(|focus| focus.element)
        } else {
            None
        }
    }

    pub fn freedom_mantle_speed(d: &CharacterDraft) -> u32 {
        if crate::play_queries::mantle_access::acquired(d, "Freedom")
            && crate::play_queries::psionic_focus::focused(&d.class_play)
        {
            10
        } else {
            0
        }
    }

    /// Effective penalties only: never erase the underlying fatigue sources.
    pub fn fatigue_severity(d: &CharacterDraft, target: &str) -> u8 {
        let raw = if crate::play_queries::combat::condition(&d.class_play, target, "exhausted") {
            2
        } else if crate::play_queries::combat::condition(&d.class_play, target, "fatigued") {
            1
        } else {
            0
        };
        // The printed exhaustion downgrade names an ally, whereas fatigue
        // suppression expressly includes the emitter.
        if raw == 2 && target == "self" {
            return raw;
        }
        if raw > 0
            && crate::play_queries::psionic_focus::focused(&d.class_play)
            && basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::Repose) > 0
        {
            raw - 1
        } else {
            raw
        }
    }

    pub fn axes(alignment: &str) -> crate::EngineResult<(i8, i8)> {
        match alignment
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '_', '-'], "")
            .as_str()
        {
            "lg" | "lawfulgood" => Ok((1, 1)),
            "ng" | "neutralgood" => Ok((0, 1)),
            "cg" | "chaoticgood" => Ok((-1, 1)),
            "ln" | "lawfulneutral" => Ok((1, 0)),
            "n" | "tn" | "neutral" | "trueneutral" => Ok((0, 0)),
            "cn" | "chaoticneutral" => Ok((-1, 0)),
            "le" | "lawfulevil" => Ok((1, -1)),
            "ne" | "neutralevil" => Ok((0, -1)),
            "ce" | "chaoticevil" => Ok((-1, -1)),
            _ => Err(crate::EngineError::invalid_input(
                "Record one of the nine standard alignments for Divine Mind patron qualification",
            )),
        }
    }

    pub fn compatible(character: &str, deity: &str) -> crate::EngineResult<bool> {
        let (law, moral) = axes(character)?;
        let (divine_law, divine_moral) = axes(deity)?;
        Ok(law * divine_law != -1 && moral * divine_moral != -1)
    }

    pub fn mantle_granted(d: &CharacterDraft, name: &str) -> bool {
        granted_mantle(d, name).is_some()
    }

    pub fn granted_mantle<'a>(
        d: &'a CharacterDraft,
        name: &str,
    ) -> Option<&'a pcgen_core::character::DivineMindMantle> {
        granted_mantle_acquisition(d, name).map(|(_, record)| record)
    }

    pub fn granted_mantle_acquisition<'a>(
        d: &'a CharacterDraft,
        name: &str,
    ) -> Option<(u32, &'a pcgen_core::character::DivineMindMantle)> {
        if !active(d) {
            return None;
        }
        d.divine_mind_mantles
            .iter()
            .find(|(slot, record)| {
                [1, 6, 12].contains(slot)
                    && d.level_in_class("Divine Mind") >= **slot
                    && record.character_level <= d.total_level()
                    && record.mantle.eq_ignore_ascii_case(name)
                    && d.divine_mind_patron.as_ref().is_some_and(|patron| {
                        patron.deity == record.deity
                            && compatible(&d.alignment, &patron.deity_alignment) == Ok(true)
                    })
            })
            .map(|(slot, record)| (*slot, record))
    }

    pub fn aura_known(d: &CharacterDraft, aura: pcgen_core::magic::DivineMindAura) -> bool {
        if aura == pcgen_core::magic::DivineMindAura::Elements {
            return mantle_granted(d, "Elements");
        }
        if aura == pcgen_core::magic::DivineMindAura::LightAndDarkness {
            return mantle_granted(d, "Light and Darkness");
        }
        if aura == pcgen_core::magic::DivineMindAura::CorruptionAndMadness {
            return mantle_granted(d, "Corruption and Madness");
        }
        if aura == pcgen_core::magic::DivineMindAura::Destruction {
            return mantle_granted(d, "Destruction");
        }
        if aura == pcgen_core::magic::DivineMindAura::Fate {
            return mantle_granted(d, "Fate");
        }
        if aura == pcgen_core::magic::DivineMindAura::Consumption {
            return mantle_granted(d, "Consumption");
        }
        let required = match aura {
            pcgen_core::magic::DivineMindAura::Conflict => "Conflict",
            pcgen_core::magic::DivineMindAura::Time => "Time",
            pcgen_core::magic::DivineMindAura::Good => "Good",
            pcgen_core::magic::DivineMindAura::Evil => "Evil",
            pcgen_core::magic::DivineMindAura::Magic => "Magic",
            pcgen_core::magic::DivineMindAura::Law => "Law",
            pcgen_core::magic::DivineMindAura::Chaos => "Chaos",
            pcgen_core::magic::DivineMindAura::Guardian => "Guardian",
            pcgen_core::magic::DivineMindAura::Knowledge => "Knowledge",
            pcgen_core::magic::DivineMindAura::Deception => "Deception",
            pcgen_core::magic::DivineMindAura::PainAndSuffering => "Pain and Suffering",
            pcgen_core::magic::DivineMindAura::PhysicalPower => "Physical Power",
            pcgen_core::magic::DivineMindAura::Freedom => "Freedom",
            pcgen_core::magic::DivineMindAura::Life => "Life",
            pcgen_core::magic::DivineMindAura::MentalPower => "Mental Power",
            pcgen_core::magic::DivineMindAura::Communication => "Communication",
            pcgen_core::magic::DivineMindAura::Death => "Death",
            pcgen_core::magic::DivineMindAura::ThePlanes => "The Planes",
            pcgen_core::magic::DivineMindAura::Justice => "Justice",
            pcgen_core::magic::DivineMindAura::Energy => "Energy",
            pcgen_core::magic::DivineMindAura::Creation => "Creation",
            pcgen_core::magic::DivineMindAura::NaturalWorld => "Natural World",
            pcgen_core::magic::DivineMindAura::Repose => "Repose",
            pcgen_core::magic::DivineMindAura::Force => "Force",
            _ => return true,
        };
        mantle_granted(d, required)
    }

    pub fn basic_aura_bonus(
        d: &CharacterDraft,
        target: &str,
        aura: pcgen_core::magic::DivineMindAura,
    ) -> i32 {
        let level = d.level_in_class("Divine Mind");
        if !active(d)
            || !aura_known(d, aura)
            || d.encounter_ledger.divine_mind_aura_suppression().is_some()
            || !d
                .class_play
                .psionics
                .divine_mind_auras
                .as_ref()
                .is_some_and(|state| state.active.contains(&aura))
        {
            return 0;
        }
        let cap = if level >= 20 {
            3
        } else if level >= 10 {
            2
        } else {
            1
        };
        if d.class_play
            .psionics
            .divine_mind_auras
            .as_ref()
            .is_some_and(|state| {
                state.active.len() > cap
                    || state
                        .active
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                        != state.active.len()
            })
        {
            return 0;
        }
        let Some(patron) = &d.divine_mind_patron else {
            return 0;
        };
        if compatible(&d.alignment, &patron.deity_alignment) != Ok(true) {
            return 0;
        }
        let Some(origin) = d.class_play.scene.actors.get("self") else {
            return 0;
        };
        let Some(recipient) = d.class_play.scene.actors.get(target) else {
            return 0;
        };
        let radius = (5 + 5 * ((level.min(20) - 1) / 2)).min(50);
        let hostile = aura == pcgen_core::magic::DivineMindAura::CorruptionAndMadness;
        if origin.dead
            || recipient.dead
            || hostile && (target == "self" || recipient.allied)
            || !hostile
                && target != "self"
                && !recipient.allied
                && !matches!(
                    aura,
                    pcgen_core::magic::DivineMindAura::Creation
                        | pcgen_core::magic::DivineMindAura::NaturalWorld
                        | pcgen_core::magic::DivineMindAura::Consumption
                )
            || crate::play_queries::monk_actions::require_same_plane(&d.class_play, "self", target)
                .is_err()
            || crate::play_queries::targeting::distance(origin, recipient) > radius
            || target != "self"
                && !matches!(
                    recipient.path,
                    pcgen_core::class_play::TargetPath::Clear
                        | pcgen_core::class_play::TargetPath::Obscured
                )
            || matches!(
                aura,
                pcgen_core::magic::DivineMindAura::Attack
                    | pcgen_core::magic::DivineMindAura::Defense
                    | pcgen_core::magic::DivineMindAura::Perception
                    | pcgen_core::magic::DivineMindAura::Communication
            ) && crate::play_queries::combat::immune(
                &d.class_play,
                target,
                pcgen_core::class_play::BodyImmunity::MindAffecting,
            )
        {
            return 0;
        }
        if aura == pcgen_core::magic::DivineMindAura::Conflict {
            return if level >= 10 { 5 } else { 2 };
        }
        if matches!(
            aura,
            pcgen_core::magic::DivineMindAura::Time
                | pcgen_core::magic::DivineMindAura::Deception
                | pcgen_core::magic::DivineMindAura::ThePlanes
        ) {
            return 2;
        }
        if aura == pcgen_core::magic::DivineMindAura::Freedom {
            return (2 + level.min(20) / 4).min(7) as i32;
        }
        if aura == pcgen_core::magic::DivineMindAura::Life {
            return (2 + level.min(20) / 5).min(5) as i32;
        }
        if aura == pcgen_core::magic::DivineMindAura::Fate {
            return (2 + level.min(20) / 5).min(5) as i32;
        }
        if aura == pcgen_core::magic::DivineMindAura::MentalPower {
            return (2 + level.min(20) / 6) as i32;
        }
        if aura == pcgen_core::magic::DivineMindAura::Justice {
            return (1 + level.min(20) / 6) as i32;
        }
        if aura == pcgen_core::magic::DivineMindAura::Knowledge {
            return (1 + level.min(20) / 6) as i32;
        }
        if matches!(
            aura,
            pcgen_core::magic::DivineMindAura::Law | pcgen_core::magic::DivineMindAura::Chaos
        ) {
            return (2 + level.min(20) / 6) as i32;
        }
        let base = if aura == pcgen_core::magic::DivineMindAura::Perception {
            2
        } else {
            1
        };
        (base + level.min(20) / 5) as i32
    }

    pub fn basic_aura_self_bonuses(
        pack: &pcgen_core::CompiledRulePack,
        d: &CharacterDraft,
    ) -> Vec<crate::effects::TypedBonus> {
        use pcgen_core::magic::DivineMindAura::*;
        let mut result = Vec::new();
        if crate::play_queries::psionic_focus::focused(&d.class_play) {
            if focused_mantle_element(d) == Some(pcgen_core::magic::MantleElement::Water) {
                result.push(crate::effects::TypedBonus {
                    target: "SKILL.Swim".into(),
                    value: 8,
                    bonus_type: Some("Racial".into()),
                    stack_key: Some("native_divine_mind_elements_water_swim".into()),
                    source: Some("Divine Mind: Elements Mantle (Water)".into()),
                });
            }
            if focused_mantle_element(d) == Some(pcgen_core::magic::MantleElement::Earth) {
                result.push(crate::effects::TypedBonus {
                    target: "SKILL.Balance".into(),
                    value: 4,
                    bonus_type: None,
                    stack_key: Some("native_divine_mind_elements_earth_balance".into()),
                    source: Some("Divine Mind: Elements Mantle (Earth)".into()),
                });
            }
            if crate::play_queries::mantle_access::acquired(d, "Communication") {
                result.push(crate::effects::TypedBonus {
                    target: "SKILL.Diplomacy".into(),
                    value: 2,
                    bonus_type: Some("Competence".into()),
                    stack_key: Some("native_divine_mind_communication_mantle".into()),
                    source: Some("Divine Mind: Communication Mantle".into()),
                });
            }
            if crate::play_queries::mantle_access::acquired(d, "Force") {
                result.push(crate::effects::TypedBonus {
                    target: "COMBAT.AC".into(),
                    value: 1,
                    bonus_type: Some("Deflection".into()),
                    stack_key: Some("native_divine_mind_force_mantle".into()),
                    source: Some("Divine Mind: Force Mantle".into()),
                });
            }
            if crate::play_queries::mantle_access::acquired(d, "Repose") {
                result.push(crate::effects::TypedBonus {
                    target: "SKILL.Concentration".into(),
                    value: 2,
                    bonus_type: None,
                    stack_key: Some("native_divine_mind_repose_mantle".into()),
                    source: Some("Divine Mind: Repose Mantle".into()),
                });
            }
        }
        for (aura, targets) in [
            (Defense, vec!["COMBAT.AC"]),
            (Perception, vec!["INITIATIVE", "SKILL.Listen", "SKILL.Spot"]),
            (Freedom, vec!["SKILL.Escape Artist"]),
        ] {
            let value = basic_aura_bonus(d, "self", aura);
            if value > 0 {
                for target in targets {
                    result.push(crate::effects::TypedBonus {
                        target: target.into(),
                        value,
                        bonus_type: if aura == Freedom {
                            None
                        } else {
                            Some("Morale".into())
                        },
                        stack_key: if aura == Freedom {
                            Some("native_divine_mind_freedom_escape".into())
                        } else {
                            None
                        },
                        source: Some(format!("Divine Mind Aura: {aura:?}")),
                    });
                }
            }
        }
        let knowledge = basic_aura_bonus(d, "self", Knowledge);
        if knowledge > 0 {
            for skill in pack.skills.values().filter(|skill| {
                skill
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
                    || skill.name.to_ascii_lowercase().starts_with("knowledge (")
            }) {
                result.push(crate::effects::TypedBonus {
                    target: format!("SKILL.{}", skill.name),
                    value: knowledge,
                    bonus_type: None,
                    stack_key: Some(format!("native_divine_mind_knowledge_{}", skill.id)),
                    source: Some("Divine Mind Aura: Knowledge".into()),
                });
            }
        }
        if crate::play_queries::mantle_access::acquired(d, "Time") {
            result.push(crate::effects::TypedBonus {
                target: "INITIATIVE".into(),
                value: 2,
                bonus_type: None,
                stack_key: Some("native_divine_mind_time_mantle".into()),
                source: Some("Divine Mind: Time Mantle".into()),
            });
        }
        if basic_aura_bonus(d, "self", Time) > 0 {
            for (target, value) in [("INITIATIVE", 2), ("SAVE.Reflex", 1)] {
                result.push(crate::effects::TypedBonus {
                    target: target.into(),
                    value,
                    bonus_type: None,
                    stack_key: Some(format!("native_divine_mind_time_{target}")),
                    source: Some("Divine Mind Aura: Time".into()),
                });
            }
        }
        result
    }

    impl crate::Engine {
        pub fn divine_mind_patron_diagnostics(&self, d: &CharacterDraft) -> Vec<String> {
            if d.level_in_class("Divine Mind") == 0 {
                return Vec::new();
            }
            let Some(patron) = &d.divine_mind_patron else {
                return vec!["Divine Mind requires a sourced native patron selection; no mantle or power eligibility is inferred from another class's deity".into()];
            };
            match compatible(&d.alignment, &patron.deity_alignment) {
                Ok(true) => Vec::new(),
                Ok(false) => {
                    vec![
                        "Divine Mind alignment opposes its recorded deity on an alignment axis"
                            .into(),
                    ]
                }
                Err(error) => vec![error.to_string()],
            }
        }
    }
}

pub mod lurk_drain {

    use pcgen_core::class_play::{ClassPlay, LurkDrainedPoints};

    pub fn usable(state: &ClassPlay, pool: &LurkDrainedPoints) -> bool {
        state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open && turn.turn == pool.usable_turn)
    }

    pub fn temporary_available(state: &ClassPlay) -> crate::EngineResult<u32> {
        state
            .psionics
            .lurk_drained_points
            .iter()
            .filter(|pool| usable(state, pool))
            .try_fold(0u32, |sum, pool| {
                sum.checked_add(pool.remaining)
                    .ok_or_else(|| crate::EngineError::overflow("Drained PP total overflow"))
            })
    }
}

pub mod mantle_access {
    use crate::CharacterDraft;

    /// Identical, class-independent mantle benefits apply once even when both
    /// supported classes acquired that mantle. This must not qualify psychic auras
    /// or choose a class/manifester level for an ability that scales with its source.
    pub fn acquired(d: &CharacterDraft, name: &str) -> bool {
        crate::play_queries::divine_mind::mantle_granted(d, name)
            || crate::play_queries::ardent::mantle_granted(d, name)
    }
}

pub mod mantle_senses {
    use crate::CharacterDraft;
    use pcgen_core::magic::{LightDarknessSense, MantleSenseChoice};

    #[derive(Clone, Copy, Default)]
    pub struct Senses {
        pub low_light: u32,
        pub darkvision: u32,
    }

    pub enum Sense {
        LowLight(u32),
        Darkvision(u32),
    }

    /// Interpret only numeric sense labels already projected by the native trait
    /// accumulator. A formula or an unknown qualifier is not a numeric range.
    pub fn sense(mode: &str) -> crate::EngineResult<Option<Sense>> {
        use crate::EngineError;
        let normalized = mode.to_ascii_lowercase().replace([' ', '-'], "");
        let numeric = |text: &str| text.parse::<u32>().ok().filter(|value| *value > 0);
        if let Some(rest) = normalized.strip_prefix("darkvision") {
            let range = rest
                .strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
                .map(|rest| {
                    rest.strip_suffix("feet")
                        .or_else(|| rest.strip_suffix("ft."))
                        .or_else(|| rest.strip_suffix("ft"))
                        .unwrap_or(rest)
                })
                .and_then(numeric);
            return range
                .map(|value| Some(Sense::Darkvision(value)))
                .ok_or_else(|| {
                    EngineError::invalid_input(format!(
                        "Light and Darkness cannot derive a numeric darkvision range from {mode:?}"
                    ))
                });
        }
        let rest = normalized
            .strip_prefix("lowlightvision")
            .or_else(|| normalized.strip_prefix("lowlight"));
        if let Some(rest) = rest {
            if rest.is_empty() {
                return Ok(Some(Sense::LowLight(2)));
            }
            let multiplier = rest
                .strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
                .and_then(|rest| {
                    rest.strip_suffix("timesordinaryilluminationrange")
                        .and_then(numeric)
                        .or_else(|| rest.strip_prefix('x').and_then(numeric))
                })
                .filter(|value| *value >= 2);
            return multiplier
                .map(|value| Some(Sense::LowLight(value)))
                .ok_or_else(|| {
                    EngineError::invalid_input(format!(
                        "Light and Darkness cannot derive a low-light multiplier from {mode:?}"
                    ))
                });
        }
        Ok(None)
    }

    pub fn senses(modes: &[String]) -> crate::EngineResult<Senses> {
        let mut result = Senses::default();
        for mode in modes {
            match sense(mode)? {
                Some(Sense::LowLight(value)) => result.low_light = result.low_light.max(value),
                Some(Sense::Darkvision(value)) => result.darkvision = result.darkvision.max(value),
                None => {}
            }
        }
        Ok(result)
    }

    pub fn available_record(
        d: &CharacterDraft,
    ) -> crate::EngineResult<Option<&LightDarknessSense>> {
        let divine = d
            .class_play
            .psionics
            .divine_mind_sense
            .as_ref()
            .filter(|sense| {
                let Some((slot, mantle)) =
                    crate::play_queries::divine_mind::granted_mantle_acquisition(
                        d,
                        "Light and Darkness",
                    )
                else {
                    return false;
                };
                sense.character_level <= d.total_level()
                    && d.class_play
                        .psionics
                        .divine_mind_sense_acquisition
                        .as_ref()
                        .is_none_or(|record| {
                            record.slot == slot
                                && record.mantle == *mantle
                                && sense.character_level == mantle.character_level
                        })
            });
        let ardent = d
            .class_play
            .psionics
            .ardent_sense
            .as_ref()
            .filter(|record| {
                crate::play_queries::ardent::granted_mantle_acquisition(d, "Light and Darkness")
                    .is_some_and(|(slot, mantle)| {
                        slot == record.mantle_slot
                            && mantle.acquisition_class_level == record.acquisition_class_level
                            && mantle.character_level == record.sense.character_level
                            && mantle.source == record.mantle_source
                    })
            });
        if divine.is_some() && ardent.is_some() {
            return Err(crate::EngineError::needs_ruling("Two source-class Light and Darkness decisions require explicit shared-ability acquisition ordering; their enhancements are not automatically doubled"));
        }
        Ok(divine.or_else(|| ardent.map(|record| &record.sense)))
    }

    pub fn apply_light_darkness_vision(
        d: &CharacterDraft,
        modes: &mut Vec<String>,
    ) -> crate::EngineResult<()> {
        use crate::EngineError;
        let Some(record) = available_record(d)? else {
            return Ok(());
        };
        if record.character_level > d.total_level() {
            return Ok(());
        }
        let mut current = senses(modes)?;
        match record.choice {
            MantleSenseChoice::LowLightVision => current.low_light = current.low_light.max(2),
            MantleSenseChoice::Darkvision => current.darkvision = current.darkvision.max(60),
            MantleSenseChoice::DoubleLowLightVision => {
                if record.low_light_multiplier < 2 || record.darkvision_feet == 0 {
                    return Err(EngineError::rule_failure(
                        "The recorded low-light enhancement lacks both acquisition-time senses",
                    ));
                }
                current.low_light = current
                    .low_light
                    .checked_mul(2)
                    .ok_or_else(|| EngineError::overflow("Low-light range overflow"))?;
            }
            MantleSenseChoice::ExtendDarkvision => {
                if record.low_light_multiplier < 2 || record.darkvision_feet == 0 {
                    return Err(EngineError::rule_failure(
                        "The recorded darkvision enhancement lacks both acquisition-time senses",
                    ));
                }
                // Enhancement does not preserve a base sense that has expired.
                if current.darkvision > 0 {
                    current.darkvision = current
                        .darkvision
                        .checked_add(30)
                        .ok_or_else(|| EngineError::overflow("Darkvision range overflow"))?;
                }
            }
        }
        modes.retain(|mode| matches!(sense(mode), Ok(None)));
        if current.low_light > 0 {
            modes.push(format!(
                "Low-light vision ({} times ordinary illumination range)",
                current.low_light
            ));
        }
        if current.darkvision > 0 {
            modes.push(format!("Darkvision ({} feet)", current.darkvision));
        }
        Ok(())
    }
}

pub mod native_powers {

    use pcgen_core::{class_play::ClassPlay, native_powers::*};

    pub fn suppressed(state: &ClassPlay) -> bool {
        state
            .psionics
            .native_power_suppressions
            .values()
            .any(|source| source.ended.is_none())
            || crate::play_queries::dragon_adaptation::magic_suppressed(state, "self")
    }

    pub fn force_screen_bonus(state: &ClassPlay, target: &str) -> i32 {
        if target != "self" || suppressed(state) {
            return 0;
        }
        state
            .psionics
            .native_power_effects
            .values()
            .filter(|effect| {
                effect.power == NativePower::ForceScreen
                    && effect.ended.is_none()
                    && effect.expires > state.scene.encounter.seconds
            })
            .map(|effect| effect.amount as i32)
            .max()
            .unwrap_or(0)
    }

    pub fn burst_speed(state: &ClassPlay) -> i32 {
        if suppressed(state) {
            return 0;
        }
        state
            .psionics
            .native_power_effects
            .iter()
            .filter(|(id, effect)| {
                effect.power == NativePower::Burst
                    && effect.ended.is_none()
                    && effect.expires > state.scene.encounter.seconds
                    && state
                        .psionics
                        .native_power_turns
                        .get(*id)
                        .is_none_or(|turn| {
                            state
                                .combat
                                .tactics
                                .reactive_actions
                                .as_ref()
                                .is_some_and(|ledger| ledger.turn == *turn)
                        })
            })
            .map(|(_, effect)| effect.amount as i32)
            .max()
            .unwrap_or(0)
    }

    pub fn skill_bonuses(state: &ClassPlay) -> Vec<crate::effects::TypedBonus> {
        if suppressed(state) {
            return Vec::new();
        }
        state
            .psionics
            .native_power_effects
            .values()
            .filter(|effect| {
                effect.power == NativePower::Chameleon
                    && effect.ended.is_none()
                    && effect.expires > state.scene.encounter.seconds
            })
            .map(|effect| crate::effects::TypedBonus {
                target: "SKILL.Hide".into(),
                value: effect.amount as i32,
                bonus_type: Some("Enhancement".into()),
                stack_key: None,
                source: Some("Power: Chameleon".into()),
            })
            .collect()
    }

    pub fn attack_bonuses(state: &ClassPlay) -> Vec<crate::effects::TypedBonus> {
        if suppressed(state) {
            return Vec::new();
        }
        state
            .psionics
            .native_power_effects
            .values()
            .filter(|effect| {
                effect.power == NativePower::OffensivePrecognition
                    && effect.ended.is_none()
                    && effect.expires > state.scene.encounter.seconds
            })
            .map(|effect| crate::effects::TypedBonus {
                target: "TOHIT".into(),
                value: effect.amount as i32,
                bonus_type: Some("Insight".into()),
                stack_key: None,
                source: Some("Power: Offensive Precognition".into()),
            })
            .collect()
    }
}

pub mod psionic_drain {

    use pcgen_core::class_play::ClassPlay;

    pub fn blocked(state: &ClassPlay, target: &str, resource: &str) -> bool {
        let power = state
            .psionics
            .power_manifester_resources
            .get(target)
            .and_then(|ledger| ledger.known.get(resource))
            .map(|entry| entry.power.as_str());
        state.psionics.psionic_level_losses.iter().any(|loss| {
            loss.target == target
                && (loss.resource == resource || power == Some(loss.power.as_str()))
                && loss.ended.is_none()
                && loss.expires > state.scene.encounter.seconds
        })
    }
}

pub mod psionic_focus {

    pub fn focused(state: &pcgen_core::class_play::ClassPlay) -> bool {
        state.psionics.psionic_focus.is_some()
            && (state
                .psionics
                .psionic_reserve
                .as_ref()
                .is_some_and(|reserve| reserve.available > 0)
                || crate::play_queries::lurk_drain::temporary_available(state)
                    .is_ok_and(|points| points > 0))
            && state
                .scene
                .actors
                .get("self")
                .is_some_and(|actor| !actor.dead && !actor.unconscious)
            && !["unconscious", "sleeping", "asleep", "meditative trance"]
                .iter()
                .any(|name| crate::play_queries::combat::condition(state, "self", name))
    }
}
