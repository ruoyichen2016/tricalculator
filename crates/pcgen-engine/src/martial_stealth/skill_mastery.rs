//! Rogue Skill Mastery choices and the exception to stress-based take-10 bans.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use std::collections::BTreeSet;

const ABILITY: &str = "rogue_special_ability_~_skill_mastery";

impl Engine {
    pub fn select_historical_rogue_skill_mastery(
        &self,
        draft: &CharacterDraft,
        level: u32,
        selection: u32,
        skills: &[String],
    ) -> EngineResult<CharacterDraft> {
        let history = draft.build_history.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("Historical Skill Mastery requires acquisition history")
        })?;
        if history.recorded_through < level
            || !draft.advancement.iter().any(|frame| {
                frame.character_level == level
                    && frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Rogue")
                            && [10, 13, 16, 19].contains(&lane.class_level)
                    })
            })
        {
            return Err(EngineError::missing_evidence(
                "Identify a recorded actual Rogue special-ability acquisition frame at class level 10/13/16/19",
            ));
        }
        if draft.skill_mastery.contains_key(&selection) {
            return Err(EngineError::rule_failure(
                "This Skill Mastery selection is already recorded",
            ));
        }
        if !draft.skill_mastery.is_empty()
            && !history.events.iter().any(|event| {
                matches!(
                    event.action,
                    pcgen_core::build::Acquisition::RogueSkillMastery { .. }
                )
            })
        {
            return Err(EngineError::missing_evidence(
                "Existing legacy Skill Mastery records need original-event reconciliation before mixing historical selections",
            ));
        }
        let original = draft
            .build_at(level, usize::MAX)
            .map_err(EngineError::from_legacy)?;
        let selected = self.select_rogue_skill_mastery(&original, selection, skills)?;
        let record = selected
            .skill_mastery
            .get(&selection)
            .cloned()
            .ok_or_else(|| {
                EngineError::missing_evidence("Original Skill Mastery selection unavailable")
            })?;
        let mut updated = draft.clone();
        let history = updated
            .build_history
            .as_mut()
            .ok_or_else(|| EngineError::missing_evidence("Acquisition history disappeared"))?;
        let index = history.events.partition_point(|event| event.level <= level);
        history.events.insert(
            index,
            pcgen_core::build::BuildEvent {
                level,
                action: pcgen_core::build::Acquisition::RogueSkillMastery { selection, record },
            },
        );
        updated
            .refresh_build_projection()
            .map_err(EngineError::from_legacy)?;
        Ok(updated)
    }
    pub fn require_skill_mastery_edit(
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
                                pcgen_core::build::Acquisition::RogueSkillMastery { .. }
                            )
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        if before.skill_mastery != after.skill_mastery || events(before) != events(after) {
            return Err(EngineError::rule_failure(
                "Use actual Skill Mastery acquisition; ordinary edits cannot replace original skills, capacity or acquisition events",
            ));
        }
        Ok(())
    }
    /// Record one acquired selection. Intelligence is measured at selection time;
    /// later ability-score changes do not rewrite an already chosen skill list.
    pub fn select_rogue_skill_mastery(
        &self,
        draft: &CharacterDraft,
        selection: u32,
        skills: &[String],
    ) -> EngineResult<CharacterDraft> {
        if draft.build_history.is_some() {
            return Err(EngineError::rule_failure(
                "Use the historical Skill Mastery operation with its original acquisition character level",
            ));
        }
        if draft.skill_mastery.contains_key(&selection) {
            return Err(EngineError::rule_failure(
                "This acquired Skill Mastery selection is already recorded; later Intelligence changes do not permit reselection",
            ));
        }
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let count = mastery_count(&snapshot);
        if selection == 0 || selection > count {
            return Err(EngineError::invalid_input(
                "Choose an acquired Skill Mastery selection (numbered from 1)",
            ));
        }
        let intelligence = snapshot
            .stats
            .get("INT")
            .ok_or_else(|| EngineError::missing_evidence("Intelligence unavailable"))?;
        let required = (3 + (intelligence - 10).div_euclid(2)).max(0) as usize;
        if skills.len() != required {
            return Err(EngineError::invalid_input(format!(
                "Skill Mastery requires {required} skills at selection time"
            )));
        }
        let mut names = BTreeSet::new();
        for skill in skills {
            let definition = self
                .pack()
                .skills
                .values()
                .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
                .ok_or_else(|| EngineError::invalid_input(format!("Unknown skill: {skill}")))?;
            if !names.insert(definition.name.clone()) {
                return Err(EngineError::invalid_input(
                    "Skill Mastery requires distinct skills in each selection",
                ));
            }
        }
        let mut updated = draft.clone();
        updated.skill_mastery.insert(
            selection,
            pcgen_core::character::SkillMasterySelection {
                skills: names.into_iter().collect(),
                intelligence_modifier_at_selection: (intelligence - 10).div_euclid(2),
            },
        );
        Ok(updated)
    }

    /// Does not override trained-only requirements or skill-specific prohibitions
    /// (for example Use Magic Device); it only removes the stress restriction.
    pub fn rogue_skill_mastery_allows_stress(&self, draft: &CharacterDraft, skill: &str) -> bool {
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() || !snapshot.active_abilities.iter().any(|a| a == ABILITY) {
            return false;
        }
        let Some(definition) = self
            .pack()
            .skills
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
        else {
            return false;
        };
        (1..=mastery_count(&snapshot)).any(|n| {
            draft.skill_mastery.get(&n).is_some_and(|selection| {
                let required = selection
                    .intelligence_modifier_at_selection
                    .saturating_add(3)
                    .max(0) as usize;
                let unique: BTreeSet<_> = selection
                    .skills
                    .iter()
                    .map(|s| s.to_ascii_lowercase())
                    .collect();
                selection.skills.len() == required
                    && unique.len() == required
                    && selection.skills.iter().all(|name| {
                        self.pack()
                            .skills
                            .values()
                            .any(|s| s.name.eq_ignore_ascii_case(name))
                    })
                    && selection
                        .skills
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&definition.name))
            })
        })
    }
}

fn mastery_count(snapshot: &crate::CharacterSnapshot) -> u32 {
    snapshot
        .ability_pool_usage
        .get("rogue_special_ability")
        .map_or(0, |usage| {
            usage
                .selection_counts
                .iter()
                .filter(|(name, _)| {
                    matches!(
                        name.to_ascii_lowercase().replace(' ', "_").as_str(),
                        ABILITY | "skill_mastery"
                    )
                })
                .map(|(_, count)| *count)
                .sum()
        })
}

impl Engine {
    /// Ordinary skill total with an explicit die or take-10 declaration. Task
    /// prerequisites (such as Trapfinding) still belong to the task resolver.
    pub fn skill_check_total(
        &self,
        d: &CharacterDraft,
        skill: &str,
        die: Option<u32>,
        distracted: bool,
    ) -> EngineResult<i64> {
        self.skill_check_total_with_common_knowledge(d, skill, die, distracted, false)
    }
    pub(crate) fn skill_check_total_with_common_knowledge(
        &self,
        d: &CharacterDraft,
        skill: &str,
        die: Option<u32>,
        distracted: bool,
        common_knowledge: bool,
    ) -> EngineResult<i64> {
        self.skill_check_total_with_hand_context(d, skill, die, distracted, common_knowledge, false)
    }
    pub(crate) fn skill_check_total_with_hand_context(
        &self,
        d: &CharacterDraft,
        skill: &str,
        die: Option<u32>,
        distracted: bool,
        common_knowledge: bool,
        one_hand_climb: bool,
    ) -> EngineResult<i64> {
        if skill.eq_ignore_ascii_case("Use Rope")
            || skill.eq_ignore_ascii_case("Climb") && !one_hand_climb
        {
            crate::painful_strike::require_both_hands(&d.class_play, "self")?;
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
            .ok_or_else(|| EngineError::invalid_input("Unknown skill"))?;
        if crate::combat::blinded(&d.class_play, "self")
            && definition.name.eq_ignore_ascii_case("Spot")
        {
            return Err(EngineError::rule_failure(
                "Blindness automatically fails visual Spot checks",
            ));
        }
        if definition.name.eq_ignore_ascii_case("Listen")
            && ["deaf", "deafened"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Deafness automatically fails auditory Listen checks; independent nonauditory senses need their own resolution",
            ));
        }
        if definition.name.eq_ignore_ascii_case("Concentration") {
            crate::combat::require_attention(d)?;
        }
        if d.class_play.scene.encounter.rage.is_some() {
            let exception = ["Balance", "Escape Artist", "Intimidate", "Ride"]
                .iter()
                .any(|name| definition.name.eq_ignore_ascii_case(name));
            let restricted = definition.key_stat.as_deref().is_some_and(|stat| {
                ["CHA", "DEX", "INT"]
                    .iter()
                    .any(|name| stat.eq_ignore_ascii_case(name))
            });
            if definition.name.eq_ignore_ascii_case("Concentration") || restricted && !exception {
                return Err(EngineError::rule_failure(
                    "Rage prevents this skill check; only Balance, Escape Artist, Intimidate and Ride are exceptions among Charisma-, Dexterity- and Intelligence-based skills",
                ));
            }
        }
        let fascinated = crate::combat::condition(&d.class_play, "self", "fascinated");
        let reaction = ["Listen", "Spot"]
            .iter()
            .any(|s| definition.name.eq_ignore_ascii_case(s));
        if fascinated && !reaction {
            return Err(EngineError::rule_failure(
                "A fascinated creature cannot take active skill actions",
            ));
        }
        if definition.name.eq_ignore_ascii_case("Forgery") && !self.ordinary_language_literacy(d)? {
            return Err(EngineError::rule_failure(
                "Forgery requires literacy; a language-specific task must also establish the actual written language",
            ));
        }
        let ranks = self.actual_skill_ranks(d, &definition.id)?;
        let knowledge = definition
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
            || definition
                .name
                .to_ascii_lowercase()
                .starts_with("knowledge (");
        if definition.trained_only
            && ranks < 1.0
            && !(knowledge && (common_knowledge || crate::divine_mind::knowledge_mantle_trained(d)))
        {
            return Err(EngineError::rule_failure("This skill requires training"));
        }
        let mut input = d.clone();
        if !input.skills.keys().any(|k| {
            k.eq_ignore_ascii_case(&definition.name) || k.eq_ignore_ascii_case(&definition.id)
        }) {
            input.skills.insert(definition.name.clone(), 0.0);
        }
        let snapshot = self.evaluate(&input);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let movement_take_ten =
            [("Climb", "climb"), ("Swim", "swim")]
                .iter()
                .any(|(name, mode)| {
                    definition.name.eq_ignore_ascii_case(name)
                        && snapshot.movement.get(*mode).is_some_and(|speed| *speed > 0)
                });
        let roll = match die {
            Some(n) if (1..=20).contains(&n) => n,
            Some(_) => return Err(EngineError::invalid_input("Supply a d20 roll from 1 to 20")),
            None => {
                let deceive_item = definition.name.eq_ignore_ascii_case("Use Magic Device")
                    && d.level_in_class("Warlock") >= 4;
                if definition.name.eq_ignore_ascii_case("Use Magic Device") && !deceive_item {
                    return Err(EngineError::rule_failure(
                        "Use Magic Device take 10 requires Warlock 4 Deceive Item",
                    ));
                }
                if distracted
                    && !deceive_item
                    && !movement_take_ten
                    && !crate::swashbuckler::acrobatic_mastery(d, &definition.name)
                    && !self.rogue_skill_mastery_allows_stress(d, &definition.name)
                {
                    return Err(EngineError::rule_failure(
                        "Taking 10 while threatened or distracted requires Deceive Item for Use Magic Device, Skill Mastery, Swashbuckler Acrobatic Skill Mastery for Jump/Tumble or the matching climb/swim speed",
                    ));
                }
                10
            }
        };
        let bonus = *snapshot
            .skills
            .iter()
            .find(|(k, _)| {
                k.eq_ignore_ascii_case(&definition.name) || k.eq_ignore_ascii_case(&definition.id)
            })
            .ok_or_else(|| EngineError::missing_evidence("Skill total unavailable"))?
            .1;
        // PHB II p.35 substitutes ranks only for an actual check, never for
        // training, prerequisites, synergy or take 10. Preserve snapshot ranks.
        let knack = if die.is_some()
            && d.class_play.bard.bardic_knack_source.is_some()
            && (!definition.trained_only || ranks >= 1.0)
        {
            let substitute = d.level_in_class("Bard").div_ceil(2);
            (i64::from(substitute) - ranks.floor() as i64).max(0)
        } else {
            0
        };
        let jump_speed = if definition.name.eq_ignore_ascii_case("Jump") {
            let speed = snapshot.movement.get("walk").copied().ok_or_else(|| {
                EngineError::missing_evidence("Record a derived land speed before resolving Jump")
            })?;
            if speed < 30 {
                -6 * i64::from((30 - speed) / 10)
            } else {
                4 * i64::from((speed - 30) / 10)
            }
        } else {
            0
        };
        Ok(i64::from(roll) + i64::from(bonus) + knack + jump_speed
            - if fascinated && reaction { 4 } else { 0 })
    }
}

impl Engine {
    /// Acquired ranks only: no ability modifier, item bonus, or Knack substitution.
    pub(crate) fn actual_skill_ranks(&self, d: &CharacterDraft, skill: &str) -> EngineResult<f64> {
        let definition = self
            .pack()
            .skills
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(skill) || s.id.eq_ignore_ascii_case(skill))
            .ok_or_else(|| {
                EngineError::invalid_input("Unknown skill for actual-rank resolution")
            })?;
        let mut entries = d.skills.iter().filter(|(key, _)| {
            key.eq_ignore_ascii_case(&definition.name) || key.eq_ignore_ascii_case(&definition.id)
        });
        let ranks = entries.next().map(|(_, ranks)| *ranks).unwrap_or(0.0);
        if entries.next().is_some() {
            return Err(EngineError::invalid_input(format!(
                "Skill {} has duplicate name/ID rank entries; reconcile actual acquired ranks before using it",
                definition.name
            )));
        }
        if !ranks.is_finite() || ranks < 0.0 {
            return Err(EngineError::invalid_input(format!(
                "Skill {} needs finite nonnegative actual ranks",
                definition.name
            )));
        }
        Ok(ranks)
    }
}
