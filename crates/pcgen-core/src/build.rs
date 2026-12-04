//! Ordered acquisition inputs. Derived projections carry no ledger and cannot recurse.
use crate::{CharacterDraft, DraftSpell};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionStatus {
    Satisfied,
    Failed,
    MissingEvidence,
    NeedsRuling,
    NotImplemented,
}
impl DecisionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Satisfied => "Satisfied",
            Self::Failed => "Failed",
            Self::MissingEvidence => "Missing Evidence",
            Self::NeedsRuling => "Needs Ruling",
            Self::NotImplemented => "Not Implemented",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleTag {
    Npc,
    Gestalt,
}
impl RuleTag {
    pub fn label(self) -> &'static str {
        match self {
            Self::Npc => "NPC",
            Self::Gestalt => "Gestalt",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleDecision {
    pub level: u32,
    pub subject: String,
    pub status: DecisionStatus,
    #[serde(default)]
    pub tags: Vec<RuleTag>,
    pub explanation: String,
    pub source: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildHistory {
    pub initial_stats: BTreeMap<String, i32>,
    pub initial_alignment: String,
    /// A declaration of recorded input completeness, not an endorsement of legality.
    pub recorded_through: u32,
    pub events: Vec<BuildEvent>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildEvent {
    pub level: u32,
    pub action: Acquisition,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Acquisition {
    RangerCombatStyle {
        style: crate::favored_enemy::RangerCombatStyle,
    },
    RangerFavoredEnemy {
        record: crate::favored_enemy::FavoredEnemyAcquisition,
    },
    RogueSkillMastery {
        selection: u32,
        record: crate::character::SkillMasterySelection,
    },
    Skill {
        name: String,
        ranks: f64,
    },
    MagicMantleSkillRanks {
        record: crate::magic_mantle::MagicSkillReconciliation,
    },
    Feat {
        name: String,
    },
    /// A feat or creation flaw selected from an existing restricted pool.
    PoolFeat {
        name: String,
        pool: String,
    },
    RetrainFeat {
        old: String,
        new: String,
    },
    Spell {
        spell: DraftSpell,
    },
    CoreSpontaneousSpell {
        index: u32,
        record: crate::class_play::CoreSpontaneousAcquisition,
    },
    WizardInitialBook {
        record: crate::class_play::WizardInitialBook,
    },
    WizardSpecialization {
        record: crate::class_play::WizardSpecialization,
    },
    WizardLevelBook {
        record: crate::class_play::WizardLevelBook,
    },
    Choice {
        key: String,
        value: String,
    },
    WuJenElementalMastery {
        element: crate::magic::WuJenElement,
    },
    WuJenSpellSecret {
        class_level: u32,
        secret: crate::magic::WuJenSpellSecret,
        taboo: String,
    },
    WuJenInitialTaboo {
        taboo: String,
    },
    WuJenBonusMetamagic {
        feat: String,
    },
    WuJenExtraSpellSecret {
        slot: u32,
        record: crate::magic::ExtraWuJenSpellSecret,
    },
    WuJenBookAcquisition {
        class_level: u32,
        record: crate::magic::WuJenBookAcquisition,
        spells: Vec<DraftSpell>,
    },
    WuJenCopiedSpell {
        writing: String,
        inscription: u32,
        spell: DraftSpell,
    },
    WuJenReconstructedSpell {
        operation: String,
        spell: DraftSpell,
        source_book: Option<String>,
    },
    Evidence {
        statement: String,
    },
    AbilityIncrease {
        ability: String,
    },
}
impl Acquisition {
    pub fn label(&self) -> String {
        match self {
            Self::RangerCombatStyle { style } => {
                format!("Ranger level 2: {}", style.ability_name())
            }
            Self::RangerFavoredEnemy { record } => format!(
                "Ranger {} favored enemy: {}",
                record.ranger_level, record.new_enemy.creature_type
            ),
            Self::RogueSkillMastery { selection, record } => {
                format!("Skill Mastery {selection}: {}", record.skills.join(", "))
            }
            Self::Skill { name, ranks } => format!("{name}: +{ranks} ranks"),
            Self::MagicMantleSkillRanks { record } => format!(
                "Magic mantle {}: +{} ranks from original purchases",
                record.skill, record.additional_ranks
            ),
            Self::Feat { name } => format!("Feat: {name}"),
            Self::PoolFeat { name, pool } => format!("{pool}: {name}"),
            Self::RetrainFeat { old, new } => format!("Retrain {old} → {new}"),
            Self::Spell { spell } => format!(
                "Learn {} ({})",
                spell.name,
                spell.class_id.as_deref().unwrap_or("no track")
            ),
            Self::WizardSpecialization { record } => format!(
                "Wizard school choice {:?}; prohibited {:?}",
                record.school, record.prohibited
            ),
            Self::WizardLevelBook { record } => format!(
                "Wizard {} free book spells: {}",
                record.class_level,
                record
                    .spells
                    .iter()
                    .map(|spell| spell.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::WizardInitialBook { record } => format!(
                "Wizard initial book {}: {} spells",
                record.book,
                record.spells.len()
            ),
            Self::CoreSpontaneousSpell { record, .. } => format!(
                "{} {}: learn {}, replace {:?}",
                record.class_id, record.class_level, record.spell, record.replaced
            ),
            Self::Choice { key, value } => format!("{key}: {value}"),
            Self::WuJenElementalMastery { element } => {
                format!("Wu Jen Elemental Mastery: {element:?}")
            }
            Self::WuJenSpellSecret {
                class_level,
                secret,
                taboo,
            } => format!(
                "Wu Jen {class_level} Spell Secret: {} / {:?}; taboo: {taboo}",
                secret.spell, secret.modification
            ),
            Self::WuJenInitialTaboo { taboo } => format!("Wu Jen initial taboo: {taboo}"),
            Self::WuJenBonusMetamagic { feat } => format!("Wu Jen bonus metamagic: {feat}"),
            Self::WuJenExtraSpellSecret { slot, record } => format!(
                "Extra Spell Secret {slot}: {} / {:?}; taboo: {}",
                record.secret.spell, record.secret.modification, record.taboo
            ),
            Self::WuJenBookAcquisition {
                class_level,
                record,
                ..
            } => format!(
                "Wu Jen {class_level} free book spells: {} ({})",
                record.spells.join(", "),
                record.book
            ),
            Self::WuJenCopiedSpell { writing, spell, .. } => {
                format!("Wu Jen copied {} from writing {writing}", spell.name)
            }
            Self::WuJenReconstructedSpell {
                operation, spell, ..
            } => format!("Wu Jen book reconstruction {operation}: {}", spell.name),
            Self::Evidence { statement } => format!("Evidence: {statement}"),
            Self::AbilityIncrease { ability } => format!("{ability} +1"),
        }
    }
}
impl CharacterDraft {
    /// Materialize only recorded acquisitions, never final-state skills/feats at an earlier level.
    pub fn build_at(&self, level: u32, event_limit: usize) -> Result<Self, String> {
        let h = self
            .build_history
            .as_ref()
            .ok_or("Acquisition history is missing")?;
        let mut d = self.clone();
        d.build_history = None;
        d.preparations.clear();
        d.advancement.retain(|f| f.character_level <= level);
        if h.events
            .iter()
            .any(|event| matches!(event.action, Acquisition::RangerFavoredEnemy { .. }))
        {
            d.favored_enemies.clear();
        } else {
            let ranger = d.level_in_class("Ranger");
            d.favored_enemies
                .retain(|record| record.ranger_level <= ranger);
        }
        d.stats = h.initial_stats.clone();
        d.alignment = h.initial_alignment.clone();
        d.skills.clear();
        d.magic_skill_reconciliations.clear();
        d.spells.clear();
        d.abilities.clear();
        if h.events
            .iter()
            .any(|event| matches!(event.action, Acquisition::RogueSkillMastery { .. }))
        {
            d.skill_mastery.clear();
        }
        d.choices.clear();
        // Native historical mastery is reconstructed from its acquisition,
        // never copied backward from the final materialized selection.
        if h.events
            .iter()
            .any(|event| matches!(event.action, Acquisition::WuJenElementalMastery { .. }))
        {
            d.wu_jen_elemental_mastery = None;
        }
        for event in &h.events {
            if let Acquisition::WuJenBookAcquisition { class_level, .. } = &event.action {
                d.wu_jen_book_acquisitions.remove(class_level);
            }
            if let Acquisition::WuJenExtraSpellSecret { slot, .. } = &event.action {
                d.extra_wu_jen_spell_secrets.remove(slot);
            }
            if matches!(event.action, Acquisition::WuJenInitialTaboo { .. }) {
                d.wu_jen_taboos.remove(&1);
            }
            if let Acquisition::WuJenSpellSecret { class_level, .. } = &event.action {
                d.wu_jen_spell_secrets.remove(class_level);
                d.wu_jen_taboos.remove(class_level);
            }
        }
        d.active_states.clear();
        d.feat_acquired_at.clear();
        d.martial_training
            .acquisitions
            .retain(|a| a.character_level <= level);
        // Equipment and encounter state must never prove historical prerequisites.
        d.equipment.clear();
        d.equipment_modifiers.clear();
        d.equipment_base_items.clear();
        d.equip_slots.clear();
        d.class_play = Default::default();
        let mut wizard_book_levels = std::collections::BTreeSet::new();
        let mut core_spell_events = std::collections::BTreeSet::new();
        let mut core_spell_exchanges = std::collections::BTreeSet::new();
        let mut previous = 0;
        for e in h.events.iter().take(event_limit) {
            if e.level == 0 || e.level < previous || e.level > self.total_level() {
                return Err(
                    "Acquisition events must be ordered and belong to recorded character levels"
                        .into(),
                );
            }
            previous = e.level;
            if e.level > level {
                continue;
            }
            match &e.action {
                Acquisition::RogueSkillMastery { selection, record } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Rogue")
                                    && [10, 13, 16, 19].contains(&lane.class_level)
                            })
                    });
                    let required = record
                        .intelligence_modifier_at_selection
                        .saturating_add(3)
                        .max(0) as usize;
                    let unique = record
                        .skills
                        .iter()
                        .map(|skill| skill.to_ascii_lowercase())
                        .collect::<std::collections::BTreeSet<_>>();
                    if !acquired
                        || *selection == 0
                        || d.skill_mastery.contains_key(selection)
                        || record.skills.len() != required
                        || unique.len() != required
                    {
                        return Err("Record one distinct correctly sized Skill Mastery selection in its actual Rogue special-ability acquisition frame".into());
                    }
                    d.skill_mastery.insert(*selection, record.clone());
                }
                Acquisition::RangerFavoredEnemy { record } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Ranger")
                                    && lane.class_level == record.ranger_level
                            })
                    });
                    if !acquired
                        || [1, 5, 10, 15, 20].get(d.favored_enemies.len()).copied()
                            != Some(record.ranger_level)
                    {
                        return Err("Acquire favored enemies in order in their actual Ranger milestone frames".into());
                    }
                    d.favored_enemies.push(record.clone());
                }
                Acquisition::RangerCombatStyle { style } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Ranger")
                                    && lane.class_level == 2
                            })
                    });
                    if !acquired
                        || d.abilities.iter().any(|(_, name)| {
                            name.eq_ignore_ascii_case("Archery Combat Style")
                                || name.eq_ignore_ascii_case("Two-Weapon Fighting Combat Style")
                        })
                    {
                        return Err("Record one core combat style in the actual Ranger level-2 acquisition frame".into());
                    }
                    d.abilities
                        .push(("Special Ability".into(), style.ability_name().into()));
                }
                Acquisition::MagicMantleSkillRanks { record } => {
                    let original = d.skills.get(&record.skill).copied().unwrap_or(0.0);
                    let additional = f64::from(record.prior_cross_class_points) / 2.0;
                    let sources_valid = !record.mantle_sources.is_empty()
                        && record.mantle_sources.iter().all(|(class, source)| {
                            if class.eq_ignore_ascii_case("Ardent") {
                                d.ardent_mantles.values().any(|mantle| {
                                    mantle.mantle.eq_ignore_ascii_case("Magic")
                                        && mantle.character_level <= e.level
                                        && mantle.acquisition_class_level
                                            <= d.level_in_class("Ardent")
                                        && mantle.source == *source
                                })
                            } else if class.eq_ignore_ascii_case("Divine Mind") {
                                d.level_in_class("Divine Mind") > 0
                                    && d.divine_mind_mantles.values().any(|mantle| {
                                        mantle.mantle.eq_ignore_ascii_case("Magic")
                                            && mantle.character_level <= e.level
                                            && mantle.source == *source
                                    })
                            } else {
                                false
                            }
                        });
                    if !record.skill.eq_ignore_ascii_case("Use Magic Device")
                        || record.character_level != e.level
                        || !d.magic_skill_reconciliations.is_empty()
                        || !sources_valid
                        || record.source.trim().is_empty()
                        || record.source.len() > 4000
                        || !(1..=2000).contains(&record.prior_cross_class_points)
                        || !original.is_finite()
                        || original < additional
                        || original != record.original_ranks
                        || record.additional_ranks != additional
                        || record.resulting_ranks != original + additional
                        || record.resulting_ranks.fract() != 0.0
                        || record.resulting_ranks > f64::from(e.level.saturating_add(3))
                    {
                        return Err("Magic mantle rank acquisition requires original ordered UMD ranks, matching acquired source evidence and one bounded nonspending adjustment".into());
                    }
                    d.skills
                        .insert(record.skill.clone(), record.resulting_ranks);
                    d.magic_skill_reconciliations.push(record.clone());
                }
                Acquisition::Skill { name, ranks } => {
                    if !ranks.is_finite() || *ranks <= 0.0 {
                        return Err("Skill rank increments must be finite and positive".into());
                    }
                    let total = d.skills.entry(name.clone()).or_default();
                    *total += ranks;
                    if !total.is_finite() {
                        return Err("Skill rank total overflow".into());
                    }
                }
                Acquisition::PoolFeat { name, pool } => {
                    d.abilities.push((pool.clone(), name.clone()));
                    d.feat_acquired_at.insert(name.clone(), e.level);
                }
                Acquisition::Feat { name } => {
                    d.abilities.push(("FEAT".into(), name.clone()));
                    d.feat_acquired_at.insert(name.clone(), e.level);
                }
                Acquisition::RetrainFeat { old, new } => {
                    let i = d
                        .abilities
                        .iter()
                        .position(|(c, n)| c == "FEAT" && n == old)
                        .ok_or("Retrained feat was not previously acquired")?;
                    d.abilities[i].1 = new.clone();
                    d.feat_acquired_at.remove(old);
                    d.feat_acquired_at.insert(new.clone(), e.level);
                }
                Acquisition::Spell { spell } => d.spells.push(spell.clone()),
                Acquisition::WizardLevelBook { record } => {
                    if record.class_level < 2
                        || !wizard_book_levels.insert(record.class_level)
                        || self
                            .class_play
                            .arcane
                            .wizard_level_books
                            .get(&record.class_level)
                            != Some(record)
                        || record.spells.len() != 2
                        || record.highest_castable > 9
                        || record.source.trim().is_empty()
                        || !d.advancement.iter().any(|frame| {
                            frame.character_level == e.level
                                && frame.lanes.iter().any(|lane| {
                                    lane.class_id.eq_ignore_ascii_case("Wizard")
                                        && lane.class_level == record.class_level
                                })
                        })
                    {
                        return Err("Wizard free-spell event must match its unique protected actual class-level grant".into());
                    }
                    let mut names = std::collections::BTreeSet::new();
                    for spell in &record.spells {
                        if !names.insert(spell.name.to_ascii_lowercase())
                            || spell.level > record.highest_castable
                            || record.intelligence < 10 + spell.level as i32
                            || spell.class_id.as_deref() != Some("Wizard")
                            || spell.book.as_deref() != Some(record.book.as_str())
                            || spell.times_memorized != 0
                            || d.spells.iter().any(|old| {
                                old.class_id.as_deref() == Some("Wizard")
                                    && old.name.eq_ignore_ascii_case(&spell.name)
                            })
                        {
                            return Err(
                                "Wizard free-spell event contains invalid or already known entries"
                                    .into(),
                            );
                        }
                    }
                    d.spells.extend(record.spells.clone());
                }
                Acquisition::WizardSpecialization { record } => {
                    if self.class_play.arcane.wizard_specialization.as_ref() != Some(record)
                        || d.class_play.arcane.wizard_specialization.is_some()
                        || d.spells
                            .iter()
                            .any(|spell| spell.class_id.as_deref() == Some("Wizard"))
                        || !d.advancement.iter().any(|frame| {
                            frame.character_level == e.level
                                && frame.lanes.iter().any(|lane| {
                                    lane.class_id.eq_ignore_ascii_case("Wizard")
                                        && lane.class_level == 1
                                })
                        })
                    {
                        return Err("Wizard school choice must precede its original book grant in the actual Wizard-1 frame".into());
                    }
                    d.class_play.arcane.wizard_specialization = Some(record.clone());
                }
                Acquisition::WizardInitialBook { record } => {
                    if self.class_play.arcane.wizard_initial_book.as_ref() != Some(record)
                        || record.intelligence < 11
                        || record.source.trim().is_empty()
                        || !d.advancement.iter().any(|frame| {
                            frame.character_level == e.level
                                && frame.lanes.iter().any(|lane| {
                                    lane.class_id.eq_ignore_ascii_case("Wizard")
                                        && lane.class_level == 1
                                })
                        })
                        || d.spells.iter().any(|spell| {
                            spell
                                .class_id
                                .as_deref()
                                .is_some_and(|class| class.eq_ignore_ascii_case("Wizard"))
                        })
                    {
                        return Err("Initial Wizard book event must match its actual protected first-level grant".into());
                    }
                    let required = 3 + ((record.intelligence - 10).div_euclid(2).max(0) as usize);
                    let names = record
                        .spells
                        .iter()
                        .map(|spell| spell.name.to_ascii_lowercase())
                        .collect::<std::collections::BTreeSet<_>>();
                    if record.spells.len() > 100
                        || names.len() != record.spells.len()
                        || !record.spells.iter().any(|spell| spell.level == 0)
                        || record
                            .spells
                            .iter()
                            .filter(|spell| spell.level == 1)
                            .count()
                            != required
                        || record.spells.iter().any(|spell| {
                            spell.level > 1
                                || spell.class_id.as_deref() != Some("Wizard")
                                || spell.book.as_deref() != Some(record.book.as_str())
                                || spell.times_memorized != 0
                        })
                    {
                        return Err(
                            "Initial Wizard spellbook entries do not match their source grant"
                                .into(),
                        );
                    }
                    d.spells.extend(record.spells.clone());
                }
                Acquisition::CoreSpontaneousSpell { index, record } => {
                    if !core_spell_events.insert(*index)
                        || self
                            .class_play
                            .arcane
                            .core_spontaneous_acquisitions
                            .get(*index as usize)
                            != Some(record)
                        || !["Bard", "Sorcerer"].contains(&record.class_id.as_str())
                        || record.source.trim().is_empty()
                        || record.source.len() > 1000
                        || record.spell_level > 9
                    {
                        return Err("Core spontaneous spell event must match one unique protected actual acquisition record".into());
                    }
                    let acquired = d
                        .advancement
                        .iter()
                        .filter(|frame| frame.character_level <= e.level)
                        .flat_map(|frame| frame.lanes.iter())
                        .filter(|lane| lane.class_id.eq_ignore_ascii_case(&record.class_id))
                        .count();
                    if acquired != record.class_level as usize {
                        return Err("Core spontaneous spell event has the wrong actual class acquisition level".into());
                    }
                    if !d.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case(&record.class_id)
                                    && lane.class_level == record.class_level
                            })
                    }) {
                        return Err("Core spontaneous spell event must occur in its actual class-level acquisition frame".into());
                    }
                    if record
                        .charisma
                        .is_some_and(|score| score < 10 + record.spell_level as i32)
                        || record.highest_castable.is_some_and(|highest| {
                            highest < record.spell_level
                                || highest > 9
                                || record.replaced.is_some() && record.spell_level + 2 > highest
                        })
                    {
                        return Err("Captured core spontaneous acquisition ability/maximum spell level is insufficient".into());
                    }
                    let own = |spell: &DraftSpell| {
                        spell
                            .class_id
                            .as_deref()
                            .is_some_and(|class| class.eq_ignore_ascii_case(&record.class_id))
                    };
                    if d.spells
                        .iter()
                        .any(|spell| own(spell) && spell.name.eq_ignore_ascii_case(&record.spell))
                    {
                        return Err(
                            "Core spontaneous acquisition duplicates an already known spell".into(),
                        );
                    }
                    if let Some(limit) = record.known_limit {
                        let count = d
                            .spells
                            .iter()
                            .filter(|spell| own(spell) && spell.level == record.spell_level)
                            .count();
                        if limit == 0
                            || if record.replaced.is_some() {
                                count > limit as usize
                            } else {
                                count >= limit as usize
                            }
                        {
                            return Err("Core spontaneous acquisition exceeds its captured known-spell quota".into());
                        }
                    }
                    if let Some(old) = &record.replaced {
                        let milestone = if record.class_id == "Sorcerer" {
                            record.class_level >= 4 && record.class_level % 2 == 0
                        } else {
                            record.class_level >= 5 && (record.class_level - 5) % 3 == 0
                        };
                        if !milestone
                            || !core_spell_exchanges
                                .insert((record.class_id.clone(), record.class_level))
                        {
                            return Err(
                                "Invalid or repeated core spontaneous milestone exchange".into()
                            );
                        }
                        let at = d
                            .spells
                            .iter()
                            .position(|spell| {
                                own(spell)
                                    && spell.name.eq_ignore_ascii_case(old)
                                    && spell.level == record.spell_level
                            })
                            .ok_or(
                                "Core spontaneous exchange precedes its same-track known spell",
                            )?;
                        d.spells.remove(at);
                    }
                    d.spells.push(DraftSpell {
                        name: record.spell.clone(),
                        level: record.spell_level,
                        class_id: Some(record.class_id.clone()),
                        times_memorized: 0,
                        book: None,
                    });
                }
                Acquisition::Choice { key, value } => {
                    d.choices.insert(key.clone(), value.clone());
                }
                Acquisition::WuJenElementalMastery { element } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                    && lane.class_level == 6
                            })
                    });
                    if !acquired || d.wu_jen_elemental_mastery.is_some() {
                        return Err("Record one Elemental Mastery acquisition in the actual Wu Jen level-6 frame".into());
                    }
                    d.wu_jen_elemental_mastery = Some(*element);
                }
                Acquisition::WuJenSpellSecret {
                    class_level,
                    secret,
                    taboo,
                } => {
                    use crate::magic::SpellRule;
                    let acquired = [3, 9, 12, 15, 18].contains(class_level)
                        && self.advancement.iter().any(|frame| {
                            frame.character_level == e.level
                                && frame.lanes.iter().any(|lane| {
                                    lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                        && lane.class_level == *class_level
                                })
                        });
                    let known = secret.spell.eq_ignore_ascii_case("Read Magic")
                        || d.spells.iter().any(|spell| {
                            spell.name.eq_ignore_ascii_case(&secret.spell)
                                && spell
                                    .class_id
                                    .as_deref()
                                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                        });
                    if !acquired
                        || !known
                        || d.wu_jen_spell_secrets.contains_key(class_level)
                        || !matches!(
                            secret.modification,
                            SpellRule::Enlarge
                                | SpellRule::Extend
                                | SpellRule::Still
                                | SpellRule::Silent
                        )
                        || taboo.trim().is_empty()
                        || taboo.len() > 1000
                        || d.wu_jen_taboos
                            .values()
                            .any(|old| old.trim().eq_ignore_ascii_case(taboo.trim()))
                        || d.wu_jen_spell_secrets.values().any(|old| {
                            old.spell.eq_ignore_ascii_case(&secret.spell)
                                && old.modification == secret.modification
                        })
                    {
                        return Err("Spell Secret requires its actual class acquisition frame, a previously known Wu Jen spell, an unused modification and an additional taboo".into());
                    }
                    d.wu_jen_spell_secrets.insert(*class_level, secret.clone());
                    d.wu_jen_taboos.insert(*class_level, taboo.trim().into());
                }
                Acquisition::WuJenInitialTaboo { taboo } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                    && lane.class_level == 1
                            })
                    });
                    if !acquired
                        || d.wu_jen_taboos.contains_key(&1)
                        || taboo.trim().is_empty()
                        || taboo.len() > 1000
                        || d.wu_jen_taboos
                            .values()
                            .any(|old| old.trim().eq_ignore_ascii_case(taboo.trim()))
                    {
                        return Err("Record one distinct initial taboo in the actual Wu Jen level-1 acquisition frame".into());
                    }
                    d.wu_jen_taboos.insert(1, taboo.trim().into());
                }
                Acquisition::WuJenBonusMetamagic { feat } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                    && lane.class_level == 1
                            })
                    });
                    if !acquired
                        || feat.trim().is_empty()
                        || feat.len() > 1000
                        || d.abilities
                            .iter()
                            .any(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"))
                    {
                        return Err("Record one Wu Jen bonus metamagic feat in the actual first Wu Jen frame".into());
                    }
                    d.abilities
                        .push(("wu_jen_bonus_metamagic_1".into(), feat.trim().into()));
                    d.feat_acquired_at
                        .entry(feat.trim().into())
                        .or_insert(e.level);
                }
                Acquisition::WuJenExtraSpellSecret { slot, record } => {
                    use crate::magic::SpellRule;
                    let wu_level = self
                        .advancement
                        .iter()
                        .filter(|frame| frame.character_level <= e.level)
                        .flat_map(|frame| frame.lanes.iter())
                        .filter(|lane| lane.class_id.eq_ignore_ascii_case("Wu Jen"))
                        .map(|lane| lane.class_level)
                        .max()
                        .unwrap_or(0);
                    let known = record.secret.spell.eq_ignore_ascii_case("Read Magic")
                        || d.spells.iter().any(|spell| {
                            spell.name.eq_ignore_ascii_case(&record.secret.spell)
                                && spell
                                    .class_id
                                    .as_deref()
                                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                        });
                    let duplicate = d
                        .wu_jen_spell_secrets
                        .values()
                        .chain(
                            d.extra_wu_jen_spell_secrets
                                .values()
                                .map(|record| &record.secret),
                        )
                        .any(|old| {
                            old.spell.eq_ignore_ascii_case(&record.secret.spell)
                                && old.modification == record.secret.modification
                        });
                    if *slot == 0
                        || wu_level < 3
                        || !known
                        || record.acquired_at != e.level
                        || d.extra_wu_jen_spell_secrets.contains_key(slot)
                        || !matches!(
                            record.secret.modification,
                            SpellRule::Enlarge
                                | SpellRule::Extend
                                | SpellRule::Still
                                | SpellRule::Silent
                        )
                        || duplicate
                        || record.taboo.trim().is_empty()
                        || record.taboo.len() > 1000
                        || d.wu_jen_taboos
                            .values()
                            .chain(
                                d.extra_wu_jen_spell_secrets
                                    .values()
                                    .map(|record| &record.taboo),
                            )
                            .any(|old| old.trim().eq_ignore_ascii_case(record.taboo.trim()))
                    {
                        return Err("Extra Spell Secret requires its historical Wu Jen ability, known spell, unique modification, additional taboo and unused feat ordinal".into());
                    }
                    d.extra_wu_jen_spell_secrets.insert(*slot, record.clone());
                }
                Acquisition::WuJenBookAcquisition {
                    class_level,
                    record,
                    spells,
                } => {
                    let acquired = self.advancement.iter().any(|frame| {
                        frame.character_level == e.level
                            && frame.lanes.iter().any(|lane| {
                                lane.class_id.eq_ignore_ascii_case("Wu Jen")
                                    && lane.class_level == *class_level
                            })
                    });
                    let names = record
                        .spells
                        .iter()
                        .map(|name| name.trim().to_ascii_lowercase())
                        .collect::<std::collections::BTreeSet<_>>();
                    let entries = spells
                        .iter()
                        .map(|spell| spell.name.trim().to_ascii_lowercase())
                        .collect::<std::collections::BTreeSet<_>>();
                    if !acquired
                        || *class_level == 0
                        || record.character_level != e.level
                        || record.book.trim().is_empty()
                        || record.book.len() > 200
                        || spells.is_empty()
                        || names != entries
                        || names.len() != record.spells.len()
                        || entries.len() != spells.len()
                        || d.wu_jen_book_acquisitions.contains_key(class_level)
                        || spells.iter().any(|spell| {
                            spell.name.trim().is_empty()
                                || spell.level > 9
                                || spell.times_memorized != 0
                                || !spell
                                    .class_id
                                    .as_deref()
                                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                                || !spell.book.as_deref().is_some_and(|book| {
                                    book.trim().eq_ignore_ascii_case(record.book.trim())
                                })
                                || d.spells.iter().any(|old| {
                                    old.name.eq_ignore_ascii_case(&spell.name)
                                        && old.class_id.as_deref().is_some_and(|class| {
                                            class.eq_ignore_ascii_case("Wu Jen")
                                        })
                                })
                        })
                    {
                        return Err("Wu Jen free book acquisition requires its actual class frame, a matching spell/book record and distinct unprepared spell entries".into());
                    }
                    d.spells.extend(spells.iter().cloned());
                    d.wu_jen_book_acquisitions
                        .insert(*class_level, record.clone());
                }
                Acquisition::WuJenCopiedSpell { writing, spell, .. } => {
                    let acquired = self
                        .advancement
                        .iter()
                        .filter(|frame| frame.character_level <= e.level)
                        .flat_map(|frame| frame.lanes.iter())
                        .any(|lane| lane.class_id.eq_ignore_ascii_case("Wu Jen"));
                    if !acquired
                        || writing.trim().is_empty()
                        || spell.name.trim().is_empty()
                        || spell.level > 9
                        || spell.times_memorized != 0
                        || !spell
                            .class_id
                            .as_deref()
                            .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                        || !spell
                            .book
                            .as_deref()
                            .is_some_and(|book| !book.trim().is_empty())
                        || d.spells.iter().any(|old| {
                            old.name.eq_ignore_ascii_case(&spell.name)
                                && old
                                    .class_id
                                    .as_deref()
                                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                        })
                    {
                        return Err("Historical new-spell copying requires an acquired Wu Jen track and a distinct unprepared book entry".into());
                    }
                    d.spells.push(spell.clone());
                }
                Acquisition::WuJenReconstructedSpell {
                    operation,
                    spell,
                    source_book,
                } => {
                    let target = spell
                        .book
                        .as_deref()
                        .filter(|book| !book.trim().is_empty() && book.trim().len() <= 200);
                    let acquired = self
                        .advancement
                        .iter()
                        .filter(|frame| frame.character_level <= e.level)
                        .flat_map(|frame| frame.lanes.iter())
                        .any(|lane| lane.class_id.eq_ignore_ascii_case("Wu Jen"));
                    let known = d.spells.iter().any(|old| {
                        old.name.eq_ignore_ascii_case(&spell.name)
                            && old.level == spell.level
                            && old
                                .class_id
                                .as_deref()
                                .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                            && source_book.as_ref().is_none_or(|source| {
                                old.book.as_deref().is_some_and(|book| {
                                    book.trim().eq_ignore_ascii_case(source.trim())
                                })
                            })
                    });
                    if !acquired
                        || operation.is_empty()
                        || operation.len() > 200
                        || !operation
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
                        || spell.name.trim().is_empty()
                        || !known
                        || target.is_none()
                        || spell.times_memorized != 0
                        || spell.level > 9
                        || !spell
                            .class_id
                            .as_deref()
                            .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                        || source_book.as_ref().is_some_and(|source| {
                            source.trim().is_empty()
                                || source.trim().len() > 200
                                || target.is_some_and(|book| {
                                    book.trim().eq_ignore_ascii_case(source.trim())
                                })
                        })
                        || d.spells.iter().any(|old| {
                            old.name.eq_ignore_ascii_case(&spell.name)
                                && old
                                    .class_id
                                    .as_deref()
                                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                                && old.book.as_deref().zip(spell.book.as_deref()).is_some_and(
                                    |(old, new)| old.trim().eq_ignore_ascii_case(new.trim()),
                                )
                        })
                    {
                        return Err("Book reconstruction requires a previously known Wu Jen spell, valid source and distinct physical receiving book".into());
                    }
                    d.spells.push(spell.clone());
                }
                Acquisition::Evidence { statement } => d.active_states.push(statement.clone()),
                Acquisition::AbilityIncrease { ability } => {
                    let score = d.stats.get_mut(ability).ok_or("Unknown ability score")?;
                    *score = score.checked_add(1).ok_or("Ability score overflow")?;
                }
            }
        }
        Ok(d)
    }
    /// Final projection preserves current equipment and encounter state, separately from acquisitions.
    pub fn materialized(&self) -> Result<Self, String> {
        let mut d = match &self.build_history {
            Some(h) => self.build_at(self.total_level(), h.events.len())?,
            None => self.clone(),
        };
        d.preparations = self.preparations.clone();
        d.class_play = self.class_play.clone();
        d.equipment = self.equipment.clone();
        d.equipment_modifiers = self.equipment_modifiers.clone();
        d.equipment_base_items = self.equipment_base_items.clone();
        d.equip_slots = self.equip_slots.clone();
        Ok(d)
    }
    pub fn refresh_build_projection(&mut self) -> Result<(), String> {
        let history = self.build_history.clone();
        let preparations = self.preparations.clone();
        let mut d = self.materialized()?;
        d.build_history = history;
        d.preparations = preparations;
        *self = d;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageState {
    Recorded,
    Implemented,
    Partial,
    NotImplemented,
    #[default]
    NotAssessed,
}
impl CoverageState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Recorded => "Recorded",
            Self::Implemented => "Implemented",
            Self::Partial => "Partial",
            Self::NotImplemented => "Not Implemented",
            Self::NotAssessed => "Not Assessed",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureCoverage {
    pub data: CoverageState,
    pub qualification: CoverageState,
    pub execution: CoverageState,
    #[serde(default)]
    pub note: String,
}
impl Default for FeatureCoverage {
    fn default() -> Self {
        Self {
            data: CoverageState::Recorded,
            qualification: CoverageState::NotAssessed,
            execution: CoverageState::NotAssessed,
            note: String::new(),
        }
    }
}
