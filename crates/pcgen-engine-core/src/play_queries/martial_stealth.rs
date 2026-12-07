//! Read-only `ClassPlay` / `CharacterDraft` queries (martial_stealth).

pub mod ambush {
    use crate::CharacterDraft;

    /// The article permits alternative precision abilities for prerequisites. It
    /// does not expressly authorize summing unlike pools, so use the largest
    /// supported pool. Rogue and Spellthief are the same stacking Sneak Attack pool.
    pub fn native_precision_dice(d: &CharacterDraft) -> u32 {
        let ninja = d.level_in_class("Ninja");
        let scout = d.level_in_class("Scout");
        crate::play_queries::rogue_strike::native_sneak_dice(d)
            .max(if ninja == 0 {
                0
            } else {
                1 + (ninja.min(20) - 1) / 2
            })
            .max(if scout == 0 {
                0
            } else {
                1 + (scout.min(20) - 1) / 4
            })
    }
}

pub mod ambush_hinder {

    use pcgen_core::class_play::ClassPlay;

    pub fn active(state: &ClassPlay, target: &str) -> bool {
        state.martial_stealth.hinder_effects.iter().any(|effect| {
            effect.target == target
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
    }

    /// Each hit expires independently. The floor belongs only to Hinder: it never
    /// grants movement to a creature with zero or less than five feet of base speed.
    pub fn land_speed(state: &ClassPlay, target: &str, base: u32) -> u32 {
        if base <= 5 {
            return base;
        }
        let reduction = state
            .martial_stealth
            .hinder_effects
            .iter()
            .filter(|effect| {
                effect.target == target
                    && effect.started <= state.scene.encounter.seconds
                    && effect.expires > state.scene.encounter.seconds
            })
            .fold(0u32, |sum, effect| {
                sum.saturating_add(effect.reduction_feet)
            });
        base.saturating_sub(reduction).max(5)
    }
}

pub mod ninja {
    use crate::CharacterDraft;

    pub fn acrobatics(d: &CharacterDraft) -> i32 {
        match d.level_in_class("Ninja") {
            0..=5 => 0,
            6..=11 => 2,
            12..=17 => 4,
            _ => 6,
        }
    }
}

pub mod ninja_ki {
    use crate::CharacterDraft;

    pub fn capacity(d: &CharacterDraft, wisdom: i32) -> u32 {
        let level = d.level_in_class("Ninja");
        if level == 0 {
            0
        } else {
            (level / 2).max(1) + (wisdom - 10).div_euclid(2).max(0) as u32
        }
    }

    pub fn will_bonus(d: &CharacterDraft, wisdom: i32) -> i32 {
        if !d.class_play.combat.tactics.ninja_ki_suppressed
            && d.class_play
                .scene
                .resources
                .daily
                .get("ninja_ki")
                .copied()
                .unwrap_or(0)
                < capacity(d, wisdom)
        {
            2
        } else {
            0
        }
    }
}

pub mod rogue_strike {
    use crate::CharacterDraft;
    use pcgen_core::class_play::ClassPlay;

    pub fn native_sneak_dice(d: &CharacterDraft) -> u32 {
        let rogue = d.level_in_class("Rogue");
        (if rogue == 0 {
            0
        } else {
            1 + (rogue.min(20) - 1) / 2
        }) + crate::play_queries::spellthief::sneak_attack_dice(d)
            + extra_sneak_dice(&d.class_play)
            + if crate::play_queries::psionic_focus::focused(&d.class_play) {
                lurk_sneak_dice(d)
            } else {
                0
            }
    }

    pub fn extra_sneak_dice(state: &ClassPlay) -> u32 {
        state
            .psionics
            .lurk_extra_sneak
            .as_ref()
            .filter(|augment| {
                augment.expires > state.scene.encounter.seconds
                    && augment.activated_turn.is_none_or(|turn| {
                        state
                            .combat
                            .tactics
                            .reactive_actions
                            .as_ref()
                            .is_some_and(|ledger| ledger.turn == turn)
                    })
            })
            .map_or(0, |augment| augment.dice)
    }

    pub fn lurk_sneak_dice(d: &CharacterDraft) -> u32 {
        match d.level_in_class("Lurk") {
            0..=1 => 0,
            2..=6 => 1,
            7..=11 => 2,
            12..=16 => 3,
            _ => 4,
        }
    }

    pub fn lurk_learning_errors(d: &CharacterDraft) -> Vec<String> {
        let mut errors = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for (slot, record) in &d.class_play.psionics.lurk_powers {
            let frame = d.advancement.iter().find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Lurk") && lane.class_level == *slot
                })
            });
            let valid = *slot > 0
                && *slot <= 20
                && record.class_level == *slot
                && pcgen_core::lurk::power_level(&record.power) == Some(record.power_level)
                && record.power_level <= pcgen_core::lurk::maximum_power_level(*slot)
                && (1..=1000).contains(&record.intelligence)
                && record.intelligence >= 10 + record.power_level as i32
                && !record.source.trim().is_empty()
                && record.source.len() <= 1000
                && frame.is_some_and(|frame| frame.character_level == record.character_level);
            if !valid {
                errors.push(format!("Lurk power acquisition at class level {slot} lacks valid list, Intelligence, source or advancement-frame evidence"));
            }
            if !names.insert(record.power.trim().to_ascii_lowercase()) {
                errors.push(format!(
                    "Lurk power {} is selected more than once",
                    record.power
                ));
            }
        }
        errors
    }
}

pub mod samurai {
    use crate::CharacterDraft;

    pub fn charisma_features_active(d: &CharacterDraft) -> bool {
        d.level_in_class("Samurai") > 0
            && crate::play_queries::knight_defense::lawful(d)
            && d.class_play.combat.samurai_dishonor.is_none()
    }

    pub fn skill_bonuses(d: &CharacterDraft) -> Vec<crate::effects::TypedBonus> {
        if d.level_in_class("Samurai") < 6 || !charisma_features_active(d) {
            return vec![];
        }
        vec![crate::effects::TypedBonus {
            target: "SKILL.Intimidate".into(),
            value: 4,
            bonus_type: None,
            stack_key: Some("Samurai Staredown".into()),
            source: Some("Samurai: Staredown".into()),
        }]
    }
}

pub mod scout {
    use crate::CharacterDraft;
    use pcgen_core::{
        movement::{ArmorWeight, LoadCategory},
        EquipmentDefinition,
    };

    pub fn lightly_equipped(d: &CharacterDraft, equipment: &[EquipmentDefinition]) -> bool {
        if d.class_play
            .combat
            .land_movement
            .as_ref()
            .is_some_and(|context| context.load != LoadCategory::Light)
        {
            return false;
        }
        light_armor(d, equipment)
    }

    pub fn light_armor(d: &CharacterDraft, equipment: &[EquipmentDefinition]) -> bool {
        if let Some(armor) = d
            .class_play
            .combat
            .land_movement
            .as_ref()
            .and_then(|context| context.effective_armor_override)
        {
            return matches!(armor, ArmorWeight::None | ArmorWeight::Light);
        }
        !equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor"))
                && !item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && item.type_tags.iter().any(|tag| {
                    tag.eq_ignore_ascii_case("Medium") || tag.eq_ignore_ascii_case("Heavy")
                })
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
    }

    pub fn battle_fortitude(d: &CharacterDraft, equipment: &[EquipmentDefinition]) -> i32 {
        if !lightly_equipped(d, equipment) {
            return 0;
        }
        match d.level_in_class("Scout") {
            0..=1 => 0,
            2..=10 => 1,
            11..=19 => 2,
            _ => 3,
        }
    }

    pub fn fast_movement(d: &CharacterDraft, equipment: &[EquipmentDefinition]) -> i32 {
        if !lightly_equipped(d, equipment) {
            return 0;
        }
        match d.level_in_class("Scout") {
            0..=2 => 0,
            3..=10 => 10,
            _ => 20,
        }
    }

    pub fn effective_skirmish_level(d: &CharacterDraft) -> u32 {
        let scout = d.level_in_class("Scout");
        let ranger = d.level_in_class("Ranger");
        let has_swift_hunter = d
            .abilities
            .iter()
            .any(|(_, feat)| feat.eq_ignore_ascii_case("Swift Hunter"));
        if scout >= 3 && ranger >= 1 && has_swift_hunter {
            scout + ranger
        } else {
            scout
        }
    }

    pub fn skirmish_ac(d: &CharacterDraft, equipment: &[EquipmentDefinition]) -> i32 {
        let level = effective_skirmish_level(d);
        if level < 3
            || !lightly_equipped(d, equipment)
            || d.class_play.combat.tactics.riding_mount.is_some()
            || !d
                .class_play
                .combat
                .tactics
                .scout_turn
                .as_ref()
                .is_some_and(|turn| {
                    turn.qualifying_movement
                        && turn.expires > d.class_play.scene.encounter.seconds
                        && turn.plane
                            == crate::play_queries::monk_actions::actor_plane(&d.class_play, "self")
                })
        {
            return 0;
        }
        1 + ((level.min(20) - 3) / 4) as i32
    }

    impl crate::Engine {
        /// Read-only effective context. Preserve the real effect so it resumes if
        /// the class benefit is lost; only source-bound native magical paralysis
        /// is covered here, not poison/body facts or an ambiguous condition name.
        pub fn scout_freedom_context(&self, d: &CharacterDraft) -> Option<CharacterDraft> {
            if d.level_in_class("Scout") < 18 {
                return None;
            }
            let mut diagnostics = vec![];
            let equipment = self.resolve_equipment(d, &mut diagnostics);
            if !diagnostics.is_empty() || !lightly_equipped(d, &equipment) {
                return None;
            }
            let mut effective = d.clone();
            let castings = &d.class_play.scene.cast_effects;
            let before = effective.class_play.combat.combat_state.effects.len();
            effective
                .class_play
                .combat
                .combat_state
                .effects
                .retain(|_, effect| {
                    effect.target != "self"
                        || effect.expires <= d.class_play.scene.encounter.seconds
                        || !matches!(
                            &effect.condition,
                            pcgen_core::combat::SpellCondition::Paralyzed
                        )
                        || !castings.contains_key(&effect.casting)
                });
            (before != effective.class_play.combat.combat_state.effects.len()).then_some(effective)
        }
    }
}

pub mod swashbuckler {
    use crate::CharacterDraft;

    pub fn lightly_equipped(
        d: &CharacterDraft,
        equipment: &[pcgen_core::EquipmentDefinition],
    ) -> bool {
        use pcgen_core::movement::{ArmorWeight, LoadCategory};
        let Some(context) = &d.class_play.combat.land_movement else {
            return false;
        };
        if context.load != LoadCategory::Light {
            return false;
        }
        if let Some(armor) = context.effective_armor_override {
            return matches!(armor, ArmorWeight::None | ArmorWeight::Light);
        }
        !equipment.iter().any(|item| {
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
                && item.type_tags.iter().any(|tag| {
                    tag.eq_ignore_ascii_case("Medium") || tag.eq_ignore_ascii_case("Heavy")
                })
        })
    }

    pub fn grace(d: &CharacterDraft, equipment: &[pcgen_core::EquipmentDefinition]) -> i32 {
        let level = d.level_in_class("Swashbuckler");
        if level < 2 || !lightly_equipped(d, equipment) {
            return 0;
        }
        let effective = level.saturating_sub(
            crate::play_queries::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        match effective {
            0..=10 => 1,
            11..=19 => 2,
            _ => 3,
        }
    }
}
