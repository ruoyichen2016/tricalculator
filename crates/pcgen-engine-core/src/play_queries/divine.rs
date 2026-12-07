//! Read-only `ClassPlay` / `CharacterDraft` queries (divine).

pub mod cleric_faith {
    use crate::CharacterDraft;

    pub fn active(d: &CharacterDraft) -> bool {
        d.class_play
            .divine
            .cleric_faith_events
            .last()
            .is_none_or(|event| event.restored)
    }

    pub fn require(d: &CharacterDraft) -> crate::EngineResult<()> {
        if active(d) {
            Ok(())
        } else {
            Err(crate::EngineError::rule_failure(
                "Ex-Cleric spellcasting and domain preparation remain unavailable until actual atonement is recorded",
            ))
        }
    }

    pub fn independent_domain_grant(
        pack: &pcgen_core::CompiledRulePack,
        d: &CharacterDraft,
        domain: &str,
    ) -> bool {
        d.advancement
            .iter()
            .flat_map(|frame| frame.lanes.iter())
            .any(|lane| {
                !lane.class_id.eq_ignore_ascii_case("Cleric")
                    && lane
                        .domains
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(domain))
            })
            || crate::engine::effective_class_levels(pack, d)
                .iter()
                .filter(|level| !level.class_id.eq_ignore_ascii_case("Cleric"))
                .any(|level| {
                    crate::magic::class_magic(pack, &level.class_id).is_some_and(|magic| {
                        magic.domains.iter().any(|grant| {
                            grant.domain.eq_ignore_ascii_case(domain) && level.level >= grant.level
                        })
                    })
                })
    }

    pub fn domain_available(
        pack: &pcgen_core::CompiledRulePack,
        d: &CharacterDraft,
        domain: &str,
    ) -> bool {
        active(d) || independent_domain_grant(pack, d, domain)
    }
}

pub mod cleric_war {
    use crate::CharacterDraft;

    pub fn active_grant(d: &CharacterDraft) -> Option<&pcgen_core::class_play::ClericWarWeapon> {
        let record = d.class_play.divine.cleric_war_weapon.as_ref()?;
        if let Some(alignment) = record.deity_alignment.as_deref() {
            let (law, good) =
                crate::play_queries::spontaneous_domain::cleric_alignment_axes(&d.alignment)
                    .ok()?;
            let (deity_law, deity_good) =
                crate::play_queries::spontaneous_domain::cleric_alignment_axes(alignment).ok()?;
            if (law - deity_law).abs() + (good - deity_good).abs() > 1
                || (law, good) == (0, 0) && (deity_law, deity_good) != (0, 0)
            {
                return None;
            }
        }
        (d.level_in_class("Cleric") > 0
            && crate::play_queries::cleric_faith::active(d)
            && d.domains
                .iter()
                .any(|domain| domain.eq_ignore_ascii_case("War"))
            && d.deity
                .as_deref()
                .is_some_and(|deity| deity.eq_ignore_ascii_case(&record.deity))
            && !record.source.trim().is_empty())
        .then_some(record)
    }
}

pub mod favored_soul {
    use crate::CharacterDraft;

    /// Native chassis proficiency, independent of bonus feat acquisition.
    pub fn favored_weapon(
        pack: &pcgen_core::CompiledRulePack,
        d: &CharacterDraft,
    ) -> crate::EngineResult<Option<String>> {
        use crate::EngineError;
        if d.level_in_class("Favored Soul") == 0 {
            return Ok(None);
        }
        let deity = d
            .deity
            .as_deref()
            .or_else(|| {
                d.advancement.iter().rev().find_map(|frame| {
                    frame
                        .lanes
                        .iter()
                        .find(|lane| lane.class_id.eq_ignore_ascii_case("Favored Soul"))
                        .and_then(|lane| lane.deity.as_deref())
                })
            })
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the Favored Soul's actual deity before deriving its favored-weapon proficiency",
                )
            })?;
        let definition = pack
            .deities
            .iter()
            .find(|(id, definition)| {
                id.eq_ignore_ascii_case(deity)
                    || definition.id.eq_ignore_ascii_case(deity)
                    || definition.name.eq_ignore_ascii_case(deity)
            })
            .map(|(_, definition)| definition)
            .ok_or_else(|| {
                EngineError::rule_data("The Favored Soul deity is not in the native catalog")
            })?;
        if definition.valid_for_deity == Some(false) || definition.valid_for_follower == Some(false)
        {
            return Err(EngineError::rule_failure(
                "The selected Favored Soul deity is not available to this follower",
            ));
        }
        let weapon = definition
            .favored_weapon
            .as_ref()
            .filter(|weapon| !weapon.trim().is_empty())
            .ok_or_else(|| {
                EngineError::rule_data("The selected deity lacks an identified favored weapon")
            })?;
        Ok(Some(weapon.trim().into()))
    }

    pub fn faith_errors(pack: &pcgen_core::CompiledRulePack, d: &CharacterDraft) -> Vec<String> {
        if d.level_in_class("Favored Soul") == 0 {
            return vec![];
        }
        let deity = d.deity.as_deref().or_else(|| {
            d.advancement.iter().rev().find_map(|frame| {
                frame
                    .lanes
                    .iter()
                    .find(|lane| lane.class_id.eq_ignore_ascii_case("Favored Soul"))
                    .and_then(|lane| lane.deity.as_deref())
            })
        });
        let Some(deity) = deity else {
            return vec![];
        };
        let Some(definition) = pack
            .deities
            .iter()
            .find(|(id, definition)| {
                id.eq_ignore_ascii_case(deity)
                    || definition.id.eq_ignore_ascii_case(deity)
                    || definition.name.eq_ignore_ascii_case(deity)
            })
            .map(|(_, definition)| definition)
        else {
            return vec!["Favored Soul deity is not in the native catalog".into()];
        };
        let neutral = |alignment: &str| {
            matches!(
                alignment.trim().to_ascii_uppercase().as_str(),
                "N" | "TN" | "NN" | "NEUTRAL" | "TRUE NEUTRAL"
            )
        };
        if neutral(&d.alignment)
            && definition
                .alignment
                .as_ref()
                .is_none_or(|alignment| !neutral(alignment))
        {
            return vec!["A true-neutral Favored Soul requires a true-neutral deity with known alignment (Complete Divine p.7)".into()];
        }
        vec![]
    }

    pub fn validate_resistance_choices(d: &CharacterDraft) -> crate::EngineResult<()> {
        use crate::EngineError;
        let mut selected = std::collections::BTreeSet::new();
        for (level, choice) in &d.class_play.divine.favored_soul_resistances {
            if ![5, 10, 15].contains(level)
                || choice.source.trim().is_empty()
                || choice.source.len() > 1000
                || !selected.insert(choice.energy)
            {
                return Err(EngineError::invalid_input("Favored Soul resistance choices require distinct energy types at levels 5, 10 and 15 with bounded sources"));
            }
        }
        if let Some(source) = &d.class_play.divine.favored_soul_deitys_favor {
            if source.trim().is_empty()
                || source.len() > 1000
                || !d.class_play.divine.favored_soul_weapon_feats.is_empty()
                || !d
                    .class_play
                    .divine
                    .favored_soul_alternative_feats
                    .is_empty()
            {
                return Err(EngineError::rule_failure("Deity's Favor requires a source and cannot coexist with either replaced weapon bonus feat slot"));
            }
        }
        Ok(())
    }

    pub fn law_axis(d: &CharacterDraft) -> crate::EngineResult<i32> {
        match d.alignment.trim().to_ascii_uppercase().as_str() {
            "LG" | "LN" | "LE" | "LAWFUL GOOD" | "LAWFUL NEUTRAL" | "LAWFUL EVIL" => Ok(1),
            "CG" | "CN" | "CE" | "CHAOTIC GOOD" | "CHAOTIC NEUTRAL" | "CHAOTIC EVIL" => Ok(-1),
            "NG" | "N" | "TN" | "NN" | "NE" | "NEUTRAL GOOD" | "TRUE NEUTRAL" | "NEUTRAL"
            | "NEUTRAL EVIL" => Ok(0),
            _ => Err(crate::EngineError::missing_evidence(
                "Record a recognized alignment for Favored Soul capstone DR",
            )),
        }
    }

    pub fn damage_reduction(
        d: &CharacterDraft,
    ) -> crate::EngineResult<Option<pcgen_core::combat::PhysicalReduction>> {
        use crate::EngineError;
        if let Some(choice) = &d.class_play.divine.favored_soul_dr_choice {
            if !matches!(choice.bypass.as_str(), "silver" | "cold_iron")
                || choice.source.trim().is_empty()
                || choice.source.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Invalid Favored Soul DR choice or source",
                ));
            }
        }
        if d.level_in_class("Favored Soul") < 20
            || d.encounter_ledger.favored_soul_suppression().is_some()
        {
            return Ok(None);
        }
        use pcgen_core::combat::WeaponTrait;
        let bypass = match law_axis(d)? {
            1 => WeaponTrait::Silver,
            -1 => WeaponTrait::ColdIron,
            _ => match d
                .class_play
                .divine
                .favored_soul_dr_choice
                .as_ref()
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Choose silver or cold iron for neutral-axis Favored Soul 20 DR",
                    )
                })?
                .bypass
                .as_str()
            {
                "silver" => WeaponTrait::Silver,
                _ => WeaponTrait::ColdIron,
            },
        };
        Ok(Some(pcgen_core::combat::PhysicalReduction {
            amount: 10,
            bypass: vec![vec![bypass]],
        }))
    }

    pub fn moral_axis(d: &CharacterDraft) -> crate::EngineResult<i32> {
        match d.alignment.trim().to_ascii_uppercase().as_str() {
            "LG" | "NG" | "CG" | "LAWFUL GOOD" | "NEUTRAL GOOD" | "CHAOTIC GOOD" => Ok(1),
            "LE" | "NE" | "CE" | "LAWFUL EVIL" | "NEUTRAL EVIL" | "CHAOTIC EVIL" => Ok(-1),
            "LN" | "N" | "TN" | "NN" | "CN" | "LAWFUL NEUTRAL" | "TRUE NEUTRAL" | "NEUTRAL"
            | "CHAOTIC NEUTRAL" => Ok(0),
            _ => Err(crate::EngineError::missing_evidence(
                "Record a recognized moral alignment for Favored Soul wings",
            )),
        }
    }

    pub fn flight(
        d: &CharacterDraft,
    ) -> crate::EngineResult<Option<pcgen_core::movement::PermanentWingFlight>> {
        use crate::EngineError;
        if let Some(choice) = &d.class_play.divine.favored_soul_wing_choice {
            if !matches!(choice.appearance.as_str(), "feathered" | "batlike")
                || choice.source.trim().is_empty()
                || choice.source.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Invalid Favored Soul wing appearance/source",
                ));
            }
        }
        if d.level_in_class("Favored Soul") < 17 {
            return Ok(None);
        }
        let load = d
            .class_play
            .combat
            .land_movement
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record current carried load for permanent Favored Soul flight",
                )
            })?
            .load;
        let blocked = load != pcgen_core::movement::LoadCategory::Light;
        let appearance = match moral_axis(d)? {
            1 => Some("feathered".into()),
            -1 => Some("batlike".into()),
            _ => d
                .class_play
                .divine
                .favored_soul_wing_choice
                .as_ref()
                .map(|choice| choice.appearance.clone()),
        };
        Ok(Some(pcgen_core::movement::PermanentWingFlight {
            speed_feet: if blocked { 0 } else { 60 },
            good_maneuverability: true,
            load_prevents_flight: blocked,
            appearance,
        }))
    }
}

pub mod knight_defense {
    use crate::CharacterDraft;
    use pcgen_core::movement::{
        ArmorWeight, LandMovementContext, LandMovementResult, LoadCategory,
    };

    pub fn lawful(d: &CharacterDraft) -> bool {
        [
            "lg",
            "ln",
            "le",
            "lawful good",
            "lawful neutral",
            "lawful evil",
        ]
        .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
    }

    pub fn land_movement(
        d: &CharacterDraft,
        equipment: &[pcgen_core::EquipmentDefinition],
        normal_speed: u32,
        context: &LandMovementContext,
        run_feat: bool,
    ) -> crate::EngineResult<LandMovementResult> {
        use crate::EngineError;
        if normal_speed > 10000 || context.other_speed_cap.is_some_and(|cap| cap > 10000) {
            return Err(EngineError::invalid_input(
                "Movement constraints require bounded speeds",
            ));
        }
        let mut armor = ArmorWeight::None;
        for item in equipment.iter().filter(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor"))
                && !item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        }) {
            if armor != ArmorWeight::None {
                return Err(EngineError::rule_failure(
                    "Record only one worn armor or an explicit corrected equipment set",
                ));
            }
            armor = if item
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Heavy"))
            {
                ArmorWeight::Heavy
            } else if item
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Medium"))
            {
                ArmorWeight::Medium
            } else {
                ArmorWeight::Light
            };
        }
        armor = context.effective_armor_override.unwrap_or(armor);
        let knight = d.level_in_class("Knight");
        let mastery = armor == ArmorWeight::Medium && knight >= 4
            || armor == ArmorWeight::Heavy && knight >= 9;
        let armor_reduces = matches!(armor, ArmorWeight::Medium | ArmorWeight::Heavy)
            && !mastery
            && !context.ignores_armor_slowing;
        let load_reduces = matches!(context.load, LoadCategory::Medium | LoadCategory::Heavy)
            && !context.ignores_load_slowing;
        let overloaded = context.load == LoadCategory::Overloaded;
        let mut speed = normal_speed;
        if armor_reduces || load_reduces {
            if context
                .standard_reduced_speed
                .is_some_and(|speed| speed > normal_speed)
            {
                return Err(EngineError::invalid_input(
                    "Reduced speed cannot exceed the unencumbered speed",
                ));
            }
            speed = if let Some(reduced) = context.standard_reduced_speed {
                reduced
            } else {
                match normal_speed {
                    0 => 0,
                    20 => 15,
                    30 => 20,
                    40 => 30,
                    50 => 35,
                    60 => 40,
                    70 => 50,
                    80 => 55,
                    90 => 60,
                    100 => 70,
                    _ => {
                        return Err(EngineError::missing_evidence(
                            "This speed needs an explicit standard reduced speed from its applicable movement rule",
                        ))
                    }
                }
            };
        }
        if overloaded {
            speed = speed.min(5);
        }
        if let Some(cap) = context.other_speed_cap {
            speed = speed.min(cap);
        }
        let heavy_run = armor == ArmorWeight::Heavy || context.load == LoadCategory::Heavy;
        Ok(LandMovementResult {
            unencumbered_speed: normal_speed,
            effective_armor: armor,
            armor_mastery_applies: mastery,
            armor_reduces_speed: armor_reduces,
            load_reduces_speed: load_reduces,
            speed,
            run_multiplier: if overloaded || speed == 0 {
                0
            } else {
                (if heavy_run { 3 } else { 4 }) + u32::from(run_feat)
            },
            overloaded_full_round: overloaded,
        })
    }
}

pub mod paladin {
    use crate::CharacterDraft;

    /// Paladin standing is independent of CPsi Divine Mind's Divine Grace grant.
    pub fn standing_allows(d: &CharacterDraft) -> bool {
        d.class_play.divine.paladin_fall.is_none()
            && ["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
    }

    pub fn active(d: &CharacterDraft) -> bool {
        d.level_in_class("Paladin") > 0 && standing_allows(d)
    }

    /// Same-named Divine Grace grants apply positive Charisma once, not per class.
    pub fn divine_grace_bonus(d: &CharacterDraft, charisma: i32) -> i32 {
        if d.level_in_class("Paladin") >= 2 && active(d)
            || d.level_in_class("Divine Mind") >= 4 && crate::play_queries::divine_mind::active(d)
        {
            (charisma - 10).div_euclid(2).max(0)
        } else {
            0
        }
    }
}

pub mod spontaneous_domain {
    use crate::CharacterDraft;

    pub fn cleric_alignment_axes(alignment: &str) -> crate::EngineResult<(i8, i8)> {
        let key = alignment
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .collect::<String>()
            .to_ascii_lowercase();
        match key.as_str() {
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
                "Cleric alignment restriction requires an actual recognized alignment",
            )),
        }
    }

    impl crate::Engine {
        /// Original polarity identity; it does not restore an ACF's surrendered conversion.
        pub fn cleric_conversion_cure(
            &self,
            d: &CharacterDraft,
        ) -> crate::EngineResult<Option<bool>> {
            use crate::EngineError;
            crate::play_queries::cleric_faith::require(d)?;
            if d.level_in_class("Cleric") == 0 {
                return Ok(None);
            }
            let (_, morality) = cleric_alignment_axes(&d.alignment)?;
            let fixed = if morality != 0 {
                Some(morality > 0)
            } else if let Some(deity) = d.deity.as_deref() {
                self.pack()
                    .deities
                    .values()
                    .find(|entry| {
                        entry.id.eq_ignore_ascii_case(deity)
                            || entry.name.eq_ignore_ascii_case(deity)
                    })
                    .and_then(|entry| entry.alignment.as_deref())
                    .map(cleric_alignment_axes)
                    .transpose()?
                    .and_then(|(_, morality)| {
                        if morality == 0 {
                            None
                        } else {
                            Some(morality > 0)
                        }
                    })
            } else {
                None
            };
            if let Some(record) = &d.class_play.divine.cleric_polarity {
                if record.source.trim().is_empty()
                    || record.source.len() > 1000
                    || record.deity != d.deity
                    || cleric_alignment_axes(&record.alignment)?
                        != cleric_alignment_axes(&d.alignment)?
                {
                    return Err(EngineError::rule_failure("Permanent Cleric polarity needs its original valid source and unchanged alignment/deity context; changed context requires a separate lifecycle"));
                }
                if fixed.is_some_and(|cure| cure != record.cure) {
                    return Err(EngineError::rule_failure(
                        "Permanent Cleric polarity conflicts with current mandatory alignment polarity",
                    ));
                }
                return Ok(Some(record.cure));
            }
            if let Some(choice) = d
                .class_play
                .divine
                .spontaneous_domain_casting
                .as_ref()
                .filter(|choice| choice.original_cure.is_some())
            {
                if choice
                    .polarity_source
                    .as_deref()
                    .is_none_or(|source| source.trim().is_empty() || source.len() > 1000)
                {
                    return Err(EngineError::missing_evidence(
                        "Original ACF polarity requires its actual bounded source",
                    ));
                }
                let cure = choice.original_cure.ok_or_else(|| {
                    EngineError::missing_evidence("Original ACF polarity unavailable")
                })?;
                if fixed.is_some_and(|fixed| fixed != cure) {
                    return Err(EngineError::rule_failure("Original ACF polarity conflicts with current mandatory Cleric/deity polarity; reconcile the actual change before using alternative preparations"));
                }
                return Ok(Some(cure));
            }
            Ok(fixed)
        }
    }
}
