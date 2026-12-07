//! Error types returned by builder creation, validation, and storage workflows.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum BuilderError {
    #[error("derived values unavailable: {0}")]
    DerivedUnavailable(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported save schema {found} (current {max})")]
    UnsupportedSchema { found: u32, max: u32 },
    #[error(
        "legacy save schema {found} requires migration to current schema {expected} via pcgen-save-migrate"
    )]
    LegacySchemaRequiresMigration { found: u32, expected: u32 },
    #[error("invalid character id: {0}")]
    InvalidId(String),
    #[error("character not found: {0}")]
    NotFound(String),
    #[error("invalid point buy: {0}")]
    InvalidPointBuy(String),
    #[error("unknown race: {0}")]
    UnknownRace(String),
    #[error("unknown class: {0}")]
    UnknownClass(String),
    #[error("invalid level: {0}")]
    InvalidLevel(u32),
    #[error("invalid ability score: {0}")]
    InvalidAbilityScore(String),
    #[error("invalid skill rank: {0}")]
    InvalidSkillRank(String),
    #[error("unknown skill: {0}")]
    UnknownSkill(String),
    #[error("unknown ability category: {0}")]
    UnknownAbilityCategory(String),
    #[error("invalid ability: {0}")]
    InvalidAbility(String),
    #[error("unknown spell: {0}")]
    UnknownSpell(String),
    #[error("spell {0} is not on class {1}'s list")]
    SpellNotOnClassList(String, String),
    #[error("unknown equipment: {0}")]
    UnknownEquipment(String),
    #[error("unknown template: {0}")]
    UnknownTemplate(String),
    #[error("unknown variant: {0}")]
    UnknownVariant(String),
    #[error("invalid substitution level: {variant} for {class} level {level}")]
    InvalidSubstitutionLevel {
        class: String,
        level: u32,
        variant: String,
    },
    #[error("skill points exceeded: spent {spent:.2} > available {budget}")]
    SkillPointsExceeded { spent: f64, budget: u32 },
    #[error(
        "skill {skill} has {ranks:.1} ranks, over the maximum of {max:.1} \
         (SRD: max rank is character level + 3, or half that for a cross-class skill)"
    )]
    SkillRankExceeded { skill: String, ranks: f64, max: f64 },
    #[error("equipment budget exceeded: spent {spent:.2} > budget {budget:.2}")]
    EquipmentBudgetExceeded { spent: f64, budget: f64 },
    #[error("invalid favored class bonus: {0}")]
    InvalidFcb(String),
    #[error("archetype stack conflict on {class_id}: {error}")]
    ArchetypeConflict {
        class_id: String,
        error: pcgen_core::slot_algebra::SlotConflictError,
    },
    #[error("domain error: {0}")]
    Core(#[from] pcgen_core::CoreError),
}
