//! SRD Ranger: choices at levels 1/5/10/15/20 and nonstacking target bonuses.
use crate::{CharacterDraft, Engine};
use pcgen_core::favored_enemy::*;
use std::collections::BTreeMap;

fn canonical(c: &EnemyCategory) -> Result<EnemyCategory, String> {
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
        _ => return Err("Choose a core favored-enemy creature type".into()),
    };
    if let Some(allowed) = allowed {
        if !sub.as_deref().is_some_and(|s| allowed.contains(&s)) {
            return Err("Choose a listed subtype for humanoid or outsider".into());
        }
    } else if sub.is_some() {
        return Err("This favored-enemy category does not take a subtype".into());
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
    ) -> Result<CharacterDraft, String> {
        if !at_acquisition || d.level_in_class("Ranger") < 2 {
            return Err("Identify the actual core Ranger level-2 combat style acquisition".into());
        }
        let style = if style.eq_ignore_ascii_case("archery") {
            RangerCombatStyle::Archery
        } else if style.eq_ignore_ascii_case("two-weapon fighting") {
            RangerCombatStyle::TwoWeaponFighting
        } else {
            return Err("Choose core Archery or Two-Weapon Fighting combat style".into());
        };
        let name = style.ability_name();
        if d.abilities.iter().any(|(_, name)| {
            name.eq_ignore_ascii_case("Archery Combat Style")
                || name.eq_ignore_ascii_case("Two-Weapon Fighting Combat Style")
        }) {
            return Err("A core Ranger combat style is already selected and cannot be changed by another acquisition".into());
        }
        if !self
            .pack()
            .entities
            .iter()
            .any(|entity| entity.name.eq_ignore_ascii_case(name))
        {
            return Err(
                "The selected Ranger style is not present in the active native catalog".into(),
            );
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
                .ok_or("The actual Ranger level-2 acquisition frame is missing")?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or("Acquisition history disappeared")?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::RangerCombatStyle { .. }
                    )
                })
            {
                return Err("Record history through Ranger level 2 and retain its existing unique style event".into());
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
            updated.refresh_build_projection()?;
        } else {
            if d.level_in_class("Ranger") != 2 {
                return Err("A projection without acquisition history can choose a style only at current Ranger level 2".into());
            }
            updated
                .abilities
                .push(("Special Ability".into(), name.into()));
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn require_core_ranger_style_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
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
            return Err("Use native Ranger acquisitions; ordinary edits cannot replace, remove or move style/favored-enemy historical events".into());
        }
        if before.favored_enemies != after.favored_enemies {
            return Err("Use actual favored-enemy acquisition instead of rewriting established categories or bonus increases".into());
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
            return Err("Core Ranger combat styles are mutually exclusive".into());
        }
        if old.len() <= 1 && old != new {
            return Err("Use the actual Ranger level-2 style acquisition operation; ordinary edits cannot add, replace or remove an established core style choice".into());
        }
        Ok(())
    }
    pub fn favored_enemy_bonuses(
        &self,
        d: &CharacterDraft,
    ) -> Result<BTreeMap<EnemyCategory, i32>, String> {
        let mut bonuses = BTreeMap::new();
        let mut history = d.favored_enemies.clone();
        history.sort_by_key(|a| a.ranger_level);
        for (index, a) in history.iter().enumerate() {
            let expected = [1, 5, 10, 15, 20]
                .get(index)
                .ok_or("Too many favored-enemy selections")?;
            if a.ranger_level != *expected || a.ranger_level > d.level_in_class("Ranger") {
                return Err(
                    "Favored enemies must be acquired in order at Ranger levels 1/5/10/15/20"
                        .into(),
                );
            }
            let enemy = canonical(&a.new_enemy)?;
            if bonuses.insert(enemy, 2).is_some() {
                return Err("Choose a new favored-enemy category at each milestone".into());
            }
            if a.ranger_level == 1 {
                if a.increased_enemy.is_some() {
                    return Err("No extra increase at Ranger level 1".into());
                }
            } else {
                let increased = canonical(
                    a.increased_enemy
                        .as_ref()
                        .ok_or("Select an enemy to increase by +2")?,
                )?;
                *bonuses
                    .get_mut(&increased)
                    .ok_or("The increased enemy must already be selected")? += 2;
            }
        }
        Ok(bonuses)
    }
    pub fn select_favored_enemy(
        &self,
        d: &CharacterDraft,
        acquisition: FavoredEnemyAcquisition,
    ) -> Result<CharacterDraft, String> {
        let mut updated = d.clone();
        if updated
            .favored_enemies
            .iter()
            .any(|a| a.ranger_level == acquisition.ranger_level)
        {
            return Err("This milestone already has a favored-enemy choice".into());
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
                .ok_or("The actual favored-enemy milestone frame is missing")?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or("Acquisition history disappeared")?;
            if history.recorded_through < acquired {
                return Err("Record acquisition history through this Ranger milestone before selecting its favored enemy".into());
            }
            if !updated.favored_enemies.is_empty()
                && !history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::RangerFavoredEnemy { .. }
                    )
                })
            {
                return Err("Existing legacy favored enemies require explicit original-event reconciliation before adding a historical choice".into());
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
            updated.refresh_build_projection()?;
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
    ) -> Result<i32, String> {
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
    ) -> Result<i32, String> {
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
    ) -> Result<i32, String> {
        self.favored_enemy_bonus(d, target)
    }
}

impl Engine {
    pub fn scene_enemy_identity(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<EnemyIdentity, String> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Unknown scene target")?;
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
    ) -> Result<(i64, i32), String> {
        if !(1..=20).contains(&roll) {
            return Err("Supply a d20 roll from 1 to 20".into());
        }
        let canonical = ["Bluff", "Listen", "Sense Motive", "Spot", "Survival"]
            .into_iter()
            .find(|s| s.eq_ignore_ascii_case(skill))
            .ok_or("Choose a skill affected by Favored Enemy")?;
        let fascinated = crate::combat::condition(&d.class_play, "self", "fascinated");
        let reaction = canonical == "Listen" || canonical == "Spot";
        if fascinated && !reaction {
            return Err("A fascinated creature cannot perform this active skill task".into());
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
                .ok_or("Favored-enemy skill total overflow")?,
            favored,
        ))
    }
}
