//! Read-only `ClassPlay` / `CharacterDraft` queries (druid_companion).

pub mod animal_companion {
    use crate::CharacterDraft;
    use pcgen_core::druid::{AnimalCompanionGrowth, AnimalCompanionSelection};

    pub fn companion_master_level(d: &CharacterDraft) -> u32 {
        let druid = if crate::play_queries::druid_actions::druid_abilities_available(d) {
            d.level_in_class("Druid")
        } else {
            0
        };
        let ranger = d.level_in_class("Ranger");
        druid + if ranger >= 4 { ranger / 2 } else { 0 }
    }

    /// Species, effective-level deduction, aquatic restriction, Ranger-only option.
    pub const CORE_ANIMAL_COMPANIONS: &[(&str, u32, bool, bool)] = &[
        ("Badger", 0, false, false),
        ("Camel", 0, false, false),
        ("Dire Rat", 0, false, false),
        ("Dog", 0, false, false),
        ("Riding Dog", 0, false, false),
        ("Eagle", 0, false, false),
        ("Hawk", 0, false, false),
        ("Light Horse", 0, false, false),
        ("Heavy Horse", 0, false, false),
        ("Owl", 0, false, false),
        ("Pony", 0, false, false),
        ("Small Viper", 0, false, false),
        ("Medium Viper", 0, false, false),
        ("Wolf", 0, false, false),
        ("Porpoise", 0, true, false),
        ("Medium Shark", 0, true, false),
        ("Squid", 0, true, false),
        ("Manta Ray", 0, true, true),
        ("Ape", 3, false, false),
        ("Black Bear", 3, false, false),
        ("Bison", 3, false, false),
        ("Boar", 3, false, false),
        ("Cheetah", 3, false, false),
        ("Crocodile", 3, true, false),
        ("Dire Badger", 3, false, false),
        ("Dire Bat", 3, false, false),
        ("Dire Weasel", 3, false, false),
        ("Leopard", 3, false, false),
        ("Monitor Lizard", 3, false, false),
        ("Large Shark", 3, true, false),
        ("Constrictor Snake", 3, false, false),
        ("Large Viper", 3, false, false),
        ("Wolverine", 3, false, false),
        ("Brown Bear", 6, false, false),
        ("Dire Wolverine", 6, false, false),
        ("Giant Crocodile", 6, false, false),
        ("Deinonychus", 6, false, false),
        ("Dire Ape", 6, false, false),
        ("Dire Boar", 6, false, false),
        ("Dire Wolf", 6, false, false),
        ("Elasmosaurus", 6, true, false),
        ("Lion", 6, false, false),
        ("Rhinoceros", 6, false, false),
        ("Huge Viper", 6, false, false),
        ("Tiger", 6, false, false),
        ("Polar Bear", 9, false, false),
        ("Dire Lion", 9, false, false),
        ("Megaraptor", 9, false, false),
        ("Huge Shark", 9, true, false),
        ("Giant Constrictor Snake", 9, false, false),
        ("Orca", 9, true, false),
        ("Dire Bear", 12, false, false),
        ("Elephant", 12, false, false),
        ("Giant Octopus", 12, true, false),
        ("Dire Shark", 15, true, false),
        ("Dire Tiger", 15, false, false),
        ("Giant Squid", 15, true, false),
        ("Triceratops", 15, false, false),
        ("Tyrannosaurus", 15, false, false),
    ];

    /// A broken continuing share is terminal, even if the companion returns later.
    pub fn shared_delivery_active(
        state: &pcgen_core::class_play::ClassPlay,
        casting: &str,
    ) -> bool {
        let Some(link) = state.companions.companion_shared_spells.get(casting) else {
            return true;
        };
        if link.ended {
            return false;
        }
        if !link.range_limited {
            return true;
        }
        if link.familiar
            && !crate::play_queries::hexblade_familiar::ordinary_profile_active(
                state,
                &link.companion,
            )
        {
            return false;
        }
        if state
            .companions
            .paladin_mount
            .as_ref()
            .is_some_and(|mount| {
                mount.actor_id == link.companion
                    && (mount.absent_actor.is_some()
                        || mount
                            .called_until
                            .is_none_or(|until| until <= state.scene.encounter.seconds))
            })
        {
            return false;
        }
        match (
            state.scene.actors.get("self"),
            state.scene.actors.get(&link.companion),
        ) {
            (Some(master), Some(companion)) => {
                crate::play_queries::targeting::distance(master, companion) <= 5
                    && crate::play_queries::monk_actions::actor_plane(state, "self")
                        == crate::play_queries::monk_actions::actor_plane(state, &link.companion)
            }
            _ => false,
        }
    }

    impl crate::Engine {
        /// Advance a sourced base animal, preserving its existing feats, racial
        /// modifiers and published save totals. Bonus HD do not resize a companion.
        pub fn animal_companion_statistics_checked(
            &self,
            d: &CharacterDraft,
            selection: &AnimalCompanionSelection,
        ) -> crate::EngineResult<Option<pcgen_core::druid::AnimalCompanionStatistics>> {
            self.companion_statistics_at_hd(d, selection, None)
        }

        /// Compatibility bridge returning `Result<_, String>` for UI/legacy callers.
        pub fn animal_companion_statistics(
            &self,
            d: &CharacterDraft,
            selection: &AnimalCompanionSelection,
        ) -> Result<Option<pcgen_core::druid::AnimalCompanionStatistics>, String> {
            self.animal_companion_statistics_checked(d, selection)
                .map_err(Into::into)
        }

        fn validate_companion_base_profile(
            base: &pcgen_core::druid::CompanionBaseProfile,
            growth: &pcgen_core::druid::AnimalCompanionGrowth,
        ) -> crate::EngineResult<()> {
            use crate::EngineError;
            if base.source.trim().is_empty()
                || !(1..=100).contains(&base.hit_dice)
                || base.hit_points < 1
                || base.hit_points > 100000
                || base.natural_armor > 100
            {
                return Err(EngineError::invalid_input(
                    "Supply a sourced animal profile with positive HD and HP",
                ));
            }
            if [
                base.base_attack_bonus,
                base.fortitude,
                base.reflex,
                base.will,
            ]
            .iter()
            .any(|value| !(-100..=1000).contains(value))
            {
                return Err(EngineError::invalid_input(
                    "Base attack and save values must be between -100 and 1000",
                ));
            }
            if base
                .armor_class
                .into_iter()
                .chain(base.touch_armor_class)
                .any(|value| !(-100..=1000).contains(&value))
            {
                return Err(EngineError::invalid_input(
                    "Base AC values must be between -100 and 1000",
                ));
            }
            for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                if !base
                    .scores
                    .get(key)
                    .is_some_and(|score| (1..=100).contains(score))
                {
                    return Err(EngineError::invalid_input(format!(
                        "Companion base {key} must be between 1 and 100"
                    )));
                }
            }
            if base.bonus_hit_die_rolls.len() != growth.bonus_hit_dice as usize
                || base
                    .bonus_hit_die_rolls
                    .iter()
                    .any(|roll| !(1..=8).contains(roll))
            {
                return Err(EngineError::missing_evidence(format!(
                    "Record {} individual bonus d8 rolls",
                    growth.bonus_hit_dice
                )));
            }
            Ok(())
        }

        fn compute_companion_skills(
            &self,
            base: &pcgen_core::druid::CompanionBaseProfile,
            total_hit_dice: u32,
        ) -> crate::EngineResult<(std::collections::BTreeMap<String, u32>, u32, u32)> {
            use crate::EngineError;
            let modifier = |score: i32| (score - 10).div_euclid(2);
            // Intelligence increases affect skill points at that HD and later,
            // without retroactively changing earlier levels' skill-point awards.
            let mut intelligence = base.scores["INT"];
            let mut additional_skill_points = 0;
            let mut unallocated_skill_points = 0;
            let mut class_skills = std::collections::BTreeSet::new();
            for name in &base.class_skills {
                let skill = self
                    .pack()
                    .skills
                    .values()
                    .find(|skill| {
                        skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                    })
                    .ok_or_else(|| EngineError::invalid_input("Unknown companion class skill"))?;
                class_skills.insert(skill.name.clone());
            }
            let mut skill_ranks_half = std::collections::BTreeMap::new();
            for (name, ranks) in &base.base_skill_ranks_half {
                let skill = self
                    .pack()
                    .skills
                    .values()
                    .find(|skill| {
                        skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                    })
                    .ok_or_else(|| EngineError::invalid_input("Unknown base companion skill"))?;
                let cap = (base.hit_dice + 3)
                    * if class_skills.contains(&skill.name) {
                        2
                    } else {
                        1
                    };
                if *ranks > cap
                    || skill_ranks_half
                        .insert(skill.name.clone(), *ranks)
                        .is_some()
                {
                    return Err(EngineError::rule_failure(
                        "Invalid base companion ranks or duplicate skill identity",
                    ));
                }
            }
            if base
                .skill_allocations
                .keys()
                .any(|hd| *hd <= base.hit_dice || *hd > base.hit_dice + 12)
            {
                return Err(EngineError::rule_failure(
                    "Skill allocations must belong to acquired bonus Hit Dice",
                ));
            }
            for hd in base.hit_dice + 1..=total_hit_dice {
                if base.ability_increases.get(&hd)
                    == Some(&pcgen_core::druid::CompanionAbility::Int)
                {
                    intelligence += 1;
                }
                let budget = (2 + modifier(intelligence)).max(1) as u32;
                additional_skill_points += budget;
                if let Some(purchases) = base.skill_allocations.get(&hd) {
                    let spent = purchases
                        .values()
                        .try_fold(0u32, |sum, points| sum.checked_add(*points))
                        .ok_or_else(|| EngineError::overflow("Skill-point overflow"))?;
                    if spent != budget {
                        return Err(EngineError::rule_failure(format!(
                            "HD {hd} requires exactly {budget} skill points"
                        )));
                    }
                    for (name, points) in purchases {
                        if *points == 0
                            || *points > 1000
                            || !self.pack().skills.values().any(|skill| skill.name == *name)
                        {
                            return Err(EngineError::invalid_input(
                                "Skill purchases require canonical skills and positive point amounts",
                            ));
                        }
                        let scale = if class_skills.contains(name) { 2 } else { 1 };
                        let ranks = skill_ranks_half.entry(name.clone()).or_insert(0);
                        *ranks = ranks
                            .checked_add(points * scale)
                            .ok_or_else(|| EngineError::overflow("Skill rank overflow"))?;
                        if *ranks > (hd + 3) * scale {
                            return Err(EngineError::rule_failure(format!(
                                "{name} exceeds its rank cap at HD {hd}"
                            )));
                        }
                    }
                } else {
                    unallocated_skill_points += budget;
                }
            }
            Ok((
                skill_ranks_half,
                additional_skill_points,
                unallocated_skill_points,
            ))
        }

        pub fn companion_statistics_at_hd(
            &self,
            d: &CharacterDraft,
            selection: &AnimalCompanionSelection,
            at_hd: Option<u32>,
        ) -> crate::EngineResult<Option<pcgen_core::druid::AnimalCompanionStatistics>> {
            use crate::EngineError;
            let Some(base) = selection.base_profile.as_ref() else {
                return Ok(None);
            };
            let mut growth = self.animal_companion_growth_checked(d, selection)?;
            Self::validate_companion_base_profile(base, &growth)?;
            if let Some(hd) = at_hd {
                if hd <= base.hit_dice || hd > base.hit_dice + growth.bonus_hit_dice {
                    return Err(EngineError::invalid_input(
                        "Historical HD is outside current acquired growth",
                    ));
                }
                growth.bonus_hit_dice = hd - base.hit_dice;
                growth.strength_dexterity_bonus = growth.bonus_hit_dice.div_ceil(2);
                growth.natural_armor_bonus = growth.strength_dexterity_bonus * 2;
            }
            let total_hit_dice = base.hit_dice + growth.bonus_hit_dice;
            if base
                .ability_increases
                .keys()
                .any(|hd| *hd <= base.hit_dice || *hd > base.hit_dice + 12 || hd % 4 != 0)
            {
                return Err(EngineError::rule_failure("Companion ability history must use four-HD thresholds acquired after the base creature's HD"));
            }
            let modifier = |score: i32| (score - 10).div_euclid(2);
            let mut scores = base.scores.clone();
            for (_, ability) in base.ability_increases.range(..=total_hit_dice) {
                *scores
                    .get_mut(ability.key())
                    .ok_or_else(|| EngineError::missing_evidence("Missing ability score"))? += 1;
            }
            for key in ["STR", "DEX"] {
                *scores
                    .get_mut(key)
                    .ok_or_else(|| EngineError::missing_evidence("Missing physical score"))? +=
                    growth.strength_dexterity_bonus as i32;
            }
            let constitution = modifier(scores["CON"]);
            let con_delta = constitution - modifier(base.scores["CON"]);
            let mut hit_points = (base.hit_points
                + i64::from(con_delta) * i64::from(base.hit_dice))
            .max(i64::from(base.hit_dice))
                + base
                    .bonus_hit_die_rolls
                    .iter()
                    .take(growth.bonus_hit_dice as usize)
                    .map(|roll| i64::from((*roll as i32 + constitution).max(1)))
                    .sum::<i64>();
            let (skill_ranks_half, additional_skill_points, unallocated_skill_points) =
                self.compute_companion_skills(base, total_hit_dice)?;
            let good_delta = (2 + total_hit_dice / 2) as i32 - (2 + base.hit_dice / 2) as i32;
            let poor_delta = (total_hit_dice / 3) as i32 - (base.hit_dice / 3) as i32;
            if base.feat_acquisitions.iter().any(|(hd, choice)| {
                *hd <= base.hit_dice
                    || *hd > base.hit_dice + 12
                    || hd % 3 != 0
                    || choice.context.hit_dice != *hd
            }) {
                return Err(EngineError::rule_failure("Feat acquisition history must match three-HD thresholds above the base creature's HD"));
            }
            let acquired_feats = base
                .feat_acquisitions
                .range(..=total_hit_dice)
                .map(|(_, choice)| choice.feat_id.as_str())
                .collect::<Vec<_>>();
            let feat_count = |name: &str| {
                acquired_feats
                    .iter()
                    .filter(|held| self.companion_feat_matches(held, name))
                    .count() as i32
            };
            hit_points += i64::from(feat_count("Toughness")) * 3;
            Ok(Some(pcgen_core::druid::AnimalCompanionStatistics {
                armor_class: base.armor_class.map(|ac| {
                    ac + growth.natural_armor_bonus as i32 + modifier(scores["DEX"])
                        - modifier(base.scores["DEX"])
                }),
                touch_armor_class: base
                    .touch_armor_class
                    .map(|ac| ac + modifier(scores["DEX"]) - modifier(base.scores["DEX"])),
                skill_ranks_half,
                unallocated_skill_points,
                total_hit_dice,
                hit_points,
                base_attack_bonus: base.base_attack_bonus + (total_hit_dice * 3 / 4) as i32
                    - (base.hit_dice * 3 / 4) as i32,
                fortitude: base.fortitude
                    + good_delta
                    + con_delta
                    + if feat_count("Great Fortitude") > 0 {
                        2
                    } else {
                        0
                    },
                reflex: base.reflex + good_delta + modifier(scores["DEX"])
                    - modifier(base.scores["DEX"])
                    + if feat_count("Lightning Reflexes") > 0 {
                        2
                    } else {
                        0
                    },
                will: base.will + poor_delta + modifier(scores["WIS"])
                    - modifier(base.scores["WIS"])
                    + if feat_count("Iron Will") > 0 { 2 } else { 0 },
                natural_armor: base.natural_armor + growth.natural_armor_bonus,
                additional_skill_points,
                additional_feat_slots: total_hit_dice / 3 - base.hit_dice / 3,
                unassigned_feat_slots: total_hit_dice / 3
                    - base.hit_dice / 3
                    - acquired_feats.len() as u32,
                unassigned_ability_increases: total_hit_dice / 4
                    - base.hit_dice / 4
                    - base.ability_increases.range(..=total_hit_dice).count() as u32,
                scores,
            }))
        }

        pub fn animal_companion_growth_checked(
            &self,
            d: &CharacterDraft,
            selection: &AnimalCompanionSelection,
        ) -> crate::EngineResult<AnimalCompanionGrowth> {
            use crate::EngineError;
            let (_, deduction, aquatic, ranger_only) = CORE_ANIMAL_COMPANIONS
                .iter()
                .find(|(name, _, _, _)| name.eq_ignore_ascii_case(selection.species.trim()))
                .ok_or_else(|| {
                    EngineError::invalid_input("Unknown Core I animal companion species")
                })?;
            let ranger = d.level_in_class("Ranger");
            let master_level = companion_master_level(d);
            if master_level <= *deduction {
                return Err(EngineError::rule_failure(
                    "This companion would have an effective Druid level below 1",
                ));
            }
            if *aquatic && !selection.aquatic_campaign {
                return Err(EngineError::rule_failure(
                    "This companion requires a wholly or partly aquatic campaign",
                ));
            }
            if *ranger_only && ranger < 4 {
                return Err(EngineError::rule_failure(
                    "This species is an additional Ranger companion option",
                ));
            }
            let unmodified = master_level - *deduction;
            let natural_bond_bonus = if self.selected_class_pair_feat(d, "Natural Bond") {
                3.min(d.total_level().saturating_sub(unmodified))
            } else {
                0
            };
            let effective_level = unmodified.saturating_add(natural_bond_bonus);
            let tier = (effective_level / 3).min(6);
            Ok(AnimalCompanionGrowth {
                natural_bond_bonus,
                master_level,
                effective_level,
                level_adjustment: *deduction,
                bonus_hit_dice: tier * 2,
                natural_armor_bonus: tier * 2,
                strength_dexterity_bonus: tier,
                bonus_tricks: tier + 1,
                evasion: effective_level >= 3,
                devotion: effective_level >= 6,
                multiattack: effective_level >= 9,
                improved_evasion: effective_level >= 15,
            })
        }

        pub fn animal_companion_growth(
            &self,
            d: &CharacterDraft,
            selection: &AnimalCompanionSelection,
        ) -> Result<AnimalCompanionGrowth, String> {
            self.animal_companion_growth_checked(d, selection)
                .map_err(Into::into)
        }
    }
}

pub mod companion_feats {

    impl crate::Engine {
        pub fn companion_feat_matches(&self, held: &str, wanted: &str) -> bool {
            held.eq_ignore_ascii_case(wanted)
                || self.pack().entities.iter().any(|entity| {
                    entity.category == pcgen_core::EntityCategory::Feat
                        && (entity.id.key.eq_ignore_ascii_case(held)
                            || entity.name.eq_ignore_ascii_case(held))
                        && (entity.id.key.eq_ignore_ascii_case(wanted)
                            || entity.name.eq_ignore_ascii_case(wanted))
                })
        }
    }
}

pub mod druid_actions {
    use crate::CharacterDraft;
    use pcgen_core::druid::WildShapeState;

    pub fn druid_alignment_allows_abilities(d: &CharacterDraft) -> bool {
        [
            "n",
            "tn",
            "neutral",
            "true neutral",
            "ng",
            "neutral good",
            "ln",
            "lawful neutral",
            "cn",
            "chaotic neutral",
            "ne",
            "neutral evil",
        ]
        .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
    }

    pub fn druid_abilities_available(d: &CharacterDraft) -> bool {
        druid_alignment_allows_abilities(d) && d.class_play.divine.druid_fall.is_none()
    }

    pub fn active_shape(d: &CharacterDraft) -> Option<&WildShapeState> {
        d.class_play.divine.wild_shape.as_ref().filter(|shape| {
            shape.expires > d.class_play.scene.encounter.seconds
                && !d
                    .class_play
                    .scene
                    .actors
                    .get("self")
                    .is_some_and(|actor| actor.dead)
        })
    }

    pub fn thousand_faces_disguise_bonus(d: &CharacterDraft) -> i32 {
        if active_shape(d).is_none()
            && d.class_play
                .divine
                .thousand_faces
                .as_ref()
                .is_some_and(|effect| {
                    effect.expires > d.class_play.scene.encounter.seconds
                        && effect.appearance.used_as_disguise
                })
        {
            10
        } else {
            0
        }
    }

    pub fn replaces_physical(d: &CharacterDraft, key: &str) -> bool {
        matches!(key, "STR" | "DEX" | "CON")
            && active_shape(d).is_some_and(|shape| shape.form.physical.is_some())
    }

    pub fn equipment_is_melded(d: &CharacterDraft, item: &str) -> bool {
        let Some(shape) = active_shape(d) else {
            return false;
        };
        shape.melded_equipment.iter().any(|melded| {
            melded.trim().eq_ignore_ascii_case(item.trim())
                || d.equipment_base_items
                    .get(&melded.to_ascii_lowercase())
                    .is_some_and(|name| name.eq_ignore_ascii_case(item))
                || d.equipment_display_names
                    .get(&melded.to_ascii_lowercase())
                    .is_some_and(|name| name.eq_ignore_ascii_case(item))
        })
    }

    pub fn shape_movement(d: &CharacterDraft) -> Option<std::collections::BTreeMap<String, u32>> {
        active_shape(d)
            .and_then(|shape| shape.form.movement.as_ref())
            .map(|movement| {
                movement
                    .speeds
                    .iter()
                    .map(|(mode, feet)| (mode.key().into(), *feet))
                    .collect()
            })
    }
}
