//! SRD Ranger: choices at levels 1/5/10/15/20 and nonstacking target bonuses.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::favored_enemy::*;
use std::collections::BTreeMap;

fn canonical(c: &EnemyCategory) -> EngineResult<EnemyCategory> {
    let kind = c
        .creature_type
        .trim()
        .to_ascii_lowercase()
        .replace(' ', "_");
    let sub = c.subtype.as_ref().map(|s| s.trim().to_ascii_lowercase());
    let allowed = match kind.as_str() {
        "humanoid" => Some(
            &[
                "aquatic",
                "dwarf",
                "elf",
                "goblinoid",
                "gnoll",
                "gnome",
                "halfling",
                "human",
                "orc",
                "reptilian",
            ][..],
        ),
        "outsider" => Some(
            &[
                "air", "chaotic", "earth", "evil", "fire", "good", "lawful", "native", "water",
            ][..],
        ),
        "aberration" | "animal" | "construct" | "dragon" | "elemental" | "fey" | "giant"
        | "magical_beast" | "monstrous_humanoid" | "ooze" | "plant" | "undead" | "vermin" => None,
        _ => {
            return Err(EngineError::invalid_input(
                "Choose a core favored-enemy creature type",
            ))
        }
    };
    if let Some(allowed) = allowed {
        if !sub.as_deref().is_some_and(|s| allowed.contains(&s)) {
            return Err(EngineError::invalid_input(
                "Choose a listed subtype for humanoid or outsider",
            ));
        }
    } else if sub.is_some() {
        return Err(EngineError::invalid_input(
            "This favored-enemy category does not take a subtype",
        ));
    }
    Ok(EnemyCategory {
        creature_type: kind,
        subtype: sub,
    })
}
impl Engine {
    pub fn select_core_ranger_combat_style(
        &self,
        d: &CharacterDraft,
        style: &str,
        at_acquisition: bool,
    ) -> EngineResult<CharacterDraft> {
        if !at_acquisition || d.level_in_class("Ranger") < 2 {
            return Err(EngineError::rule_failure(
                "Identify the actual core Ranger level-2 combat style acquisition",
            ));
        }
        let style = if style.eq_ignore_ascii_case("archery") {
            RangerCombatStyle::Archery
        } else if style.eq_ignore_ascii_case("two-weapon fighting") {
            RangerCombatStyle::TwoWeaponFighting
        } else {
            return Err(EngineError::invalid_input(
                "Choose core Archery or Two-Weapon Fighting combat style",
            ));
        };
        let name = style.ability_name();
        if d.abilities.iter().any(|(_, name)| {
            name.eq_ignore_ascii_case("Archery Combat Style")
                || name.eq_ignore_ascii_case("Two-Weapon Fighting Combat Style")
        }) {
            return Err(EngineError::rule_failure(
                "A core Ranger combat style is already selected and cannot be changed by another acquisition",
            ));
        }
        if !self
            .pack()
            .entities
            .iter()
            .any(|entity| entity.name.eq_ignore_ascii_case(name))
        {
            return Err(EngineError::rule_data(
                "The selected Ranger style is not present in the active native catalog",
            ));
        }
        let mut updated = d.clone();
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Ranger") && lane.class_level == 2
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "The actual Ranger level-2 acquisition frame is missing",
                    )
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("Acquisition history disappeared"))?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::RangerCombatStyle { .. }
                    )
                })
            {
                return Err(EngineError::missing_evidence(
                    "Record history through Ranger level 2 and retain its existing unique style event",
                ));
            }
            let index = history
                .events
                .partition_point(|event| event.level < acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::RangerCombatStyle { style },
                },
            );
            updated
                .refresh_build_projection()
                .map_err(EngineError::from_legacy)?;
        } else {
            if d.level_in_class("Ranger") != 2 {
                return Err(EngineError::missing_evidence(
                    "A projection without acquisition history can choose a style only at current Ranger level 2",
                ));
            }
            updated
                .abilities
                .push(("Special Ability".into(), name.into()));
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn require_core_ranger_style_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let events = |draft: &CharacterDraft| {
            draft
                .build_history
                .as_ref()
                .map(|history| {
                    history
                        .events
                        .iter()
                        .filter(|event| {
                            matches!(
                                event.action,
                                pcgen_core::build::Acquisition::RangerCombatStyle { .. }
                                    | pcgen_core::build::Acquisition::RangerFavoredEnemy { .. }
                            )
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        if events(before) != events(after) {
            return Err(EngineError::rule_failure(
                "Use native Ranger acquisitions; ordinary edits cannot replace, remove or move style/favored-enemy historical events",
            ));
        }
        if before.favored_enemies != after.favored_enemies {
            return Err(EngineError::rule_failure(
                "Use actual favored-enemy acquisition instead of rewriting established categories or bonus increases",
            ));
        }
        let selected = |draft: &CharacterDraft| {
            draft
                .abilities
                .iter()
                .filter_map(|(_, name)| {
                    if name.eq_ignore_ascii_case("Archery Combat Style") {
                        Some("archery")
                    } else if name.eq_ignore_ascii_case("Two-Weapon Fighting Combat Style") {
                        Some("two_weapon")
                    } else {
                        None
                    }
                })
                .collect::<std::collections::BTreeSet<_>>()
        };
        let old = selected(before);
        let new = selected(after);
        if new.len() > 1 {
            return Err(EngineError::rule_failure(
                "Core Ranger combat styles are mutually exclusive",
            ));
        }
        if old.len() <= 1 && old != new {
            return Err(EngineError::rule_failure(
                "Use the actual Ranger level-2 style acquisition operation; ordinary edits cannot add, replace or remove an established core style choice",
            ));
        }
        Ok(())
    }
    pub fn favored_enemy_bonuses(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<BTreeMap<EnemyCategory, i32>> {
        let mut bonuses = BTreeMap::new();
        let mut history = d.favored_enemies.clone();
        history.sort_by_key(|a| a.ranger_level);
        for (index, a) in history.iter().enumerate() {
            let expected = [1, 5, 10, 15, 20]
                .get(index)
                .ok_or_else(|| EngineError::rule_failure("Too many favored-enemy selections"))?;
            if a.ranger_level != *expected || a.ranger_level > d.level_in_class("Ranger") {
                return Err(EngineError::rule_failure(
                    "Favored enemies must be acquired in order at Ranger levels 1/5/10/15/20",
                ));
            }
            let enemy = canonical(&a.new_enemy)?;
            if bonuses.insert(enemy, 2).is_some() {
                return Err(EngineError::rule_failure(
                    "Choose a new favored-enemy category at each milestone",
                ));
            }
            if a.ranger_level == 1 {
                if a.increased_enemy.is_some() {
                    return Err(EngineError::rule_failure(
                        "No extra increase at Ranger level 1",
                    ));
                }
            } else {
                let increased = canonical(a.increased_enemy.as_ref().ok_or_else(|| {
                    EngineError::invalid_input("Select an enemy to increase by +2")
                })?)?;
                *bonuses.get_mut(&increased).ok_or_else(|| {
                    EngineError::rule_failure("The increased enemy must already be selected")
                })? += 2;
            }
        }
        Ok(bonuses)
    }
    pub fn select_favored_enemy(
        &self,
        d: &CharacterDraft,
        acquisition: FavoredEnemyAcquisition,
    ) -> EngineResult<CharacterDraft> {
        let mut updated = d.clone();
        if updated
            .favored_enemies
            .iter()
            .any(|a| a.ranger_level == acquisition.ranger_level)
        {
            return Err(EngineError::rule_failure(
                "This milestone already has a favored-enemy choice",
            ));
        }
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Ranger")
                            && lane.class_level == acquisition.ranger_level
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "The actual favored-enemy milestone frame is missing",
                    )
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("Acquisition history disappeared"))?;
            if history.recorded_through < acquired {
                return Err(EngineError::missing_evidence(
                    "Record acquisition history through this Ranger milestone before selecting its favored enemy",
                ));
            }
            if !updated.favored_enemies.is_empty()
                && !history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::RangerFavoredEnemy { .. }
                    )
                })
            {
                return Err(EngineError::missing_evidence(
                    "Existing legacy favored enemies require explicit original-event reconciliation before adding a historical choice",
                ));
            }
            let index = history
                .events
                .partition_point(|event| event.level < acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::RangerFavoredEnemy {
                        record: acquisition,
                    },
                },
            );
            updated
                .refresh_build_projection()
                .map_err(EngineError::from_legacy)?;
        } else {
            updated.favored_enemies.push(acquisition);
        }
        self.favored_enemy_bonuses(&updated)?;
        Ok(updated)
    }
    pub fn favored_enemy_bonus(
        &self,
        d: &CharacterDraft,
        target: &EnemyIdentity,
    ) -> EngineResult<i32> {
        let kind = target
            .creature_type
            .trim()
            .to_ascii_lowercase()
            .replace(' ', "_");
        Ok(self
            .favored_enemy_bonuses(d)?
            .iter()
            .filter(|(c, _)| {
                c.creature_type == kind
                    && c.subtype.as_ref().is_none_or(|sub| {
                        target.subtypes.iter().any(|s| s.eq_ignore_ascii_case(sub))
                    })
            })
            .map(|(_, bonus)| *bonus)
            .max()
            .unwrap_or(0))
    }
    pub fn favored_enemy_skill_bonus(
        &self,
        d: &CharacterDraft,
        target: &EnemyIdentity,
        skill: &str,
    ) -> EngineResult<i32> {
        if ["Bluff", "Listen", "Sense Motive", "Spot", "Survival"]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(skill))
        {
            self.favored_enemy_bonus(d, target)
        } else {
            Ok(0)
        }
    }
    /// Apply to weapon damage, never to attack rolls or spell damage.
    pub fn favored_enemy_weapon_damage_bonus(
        &self,
        d: &CharacterDraft,
        target: &EnemyIdentity,
    ) -> EngineResult<i32> {
        self.favored_enemy_bonus(d, target)
    }
}

impl Engine {
    pub fn scene_enemy_identity(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<EnemyIdentity> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown scene target"))?;
        Ok(EnemyIdentity {
            creature_type: actor.creature_type.clone(),
            subtypes: d
                .class_play
                .scene
                .actor_subtypes
                .get(target)
                .cloned()
                .unwrap_or_default(),
        })
    }
    /// A target-specific skill total, not a permanent addition to the sheet.
    /// The caller resolves the opposed check or task DC and its consequences.
    pub fn favored_enemy_skill_check(
        &self,
        d: &CharacterDraft,
        target: &str,
        skill: &str,
        roll: u32,
    ) -> EngineResult<(i64, i32)> {
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input("Supply a d20 roll from 1 to 20"));
        }
        let canonical = ["Bluff", "Listen", "Sense Motive", "Spot", "Survival"]
            .into_iter()
            .find(|s| s.eq_ignore_ascii_case(skill))
            .ok_or_else(|| {
                EngineError::invalid_input("Choose a skill affected by Favored Enemy")
            })?;
        let fascinated = crate::combat::condition(&d.class_play, "self", "fascinated");
        let reaction = canonical == "Listen" || canonical == "Spot";
        if fascinated && !reaction {
            return Err(EngineError::rule_failure(
                "A fascinated creature cannot perform this active skill task",
            ));
        }
        let identity = self.scene_enemy_identity(d, target)?;
        let mut input = d.clone();
        if !input
            .skills
            .keys()
            .any(|s| s.eq_ignore_ascii_case(canonical))
        {
            input.skills.insert(canonical.into(), 0.0);
        }
        let base = self.skill_check_total(&input, canonical, Some(roll), true)?;
        let favored = self.favored_enemy_skill_bonus(d, &identity, canonical)?;
        Ok((
            base.checked_add(i64::from(favored))
                .ok_or_else(|| EngineError::overflow("Favored-enemy skill total overflow"))?,
            favored,
        ))
    }
}
