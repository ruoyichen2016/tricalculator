//! Ordered acquisition inputs. Derived projections carry no ledger and cannot recurse.

mod arcane;
mod reconstruct;
mod wu_jen;

use crate::DraftSpell;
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
