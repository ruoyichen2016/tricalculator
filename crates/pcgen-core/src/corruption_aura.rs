//! Complete Psionic p.12: one check per actual hostile casting attempt.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorruptionCastingKind {
    Spell,
    SpellLike,
    Power,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptionAuraCheck {
    pub attempt: String,
    pub actor: String,
    pub resource: String,
    pub kind: CorruptionCastingKind,
    pub die: u32,
    /// Actual external actor's complete Concentration modifier for this check.
    pub modifier: i32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptionAuraOutcome {
    pub check: CorruptionAuraCheck,
    pub dc: i64,
    pub total: i64,
    pub passed: bool,
    pub aura_started: u64,
    pub aura_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptionSlaAttempt {
    pub actor: String,
    pub resource: String,
    pub spell: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub seconds: u64,
    pub aura_passed: bool,
    pub creature_type: String,
    /// Magical source type captured at the paid attempt, distinct from body type.
    #[serde(default)]
    pub magical_creature_type: Option<String>,
    pub incorporeal: bool,
    pub spirit: Option<bool>,
    pub plane: crate::class_play::EncounterPlane,
    pub casting: Option<String>,
}
