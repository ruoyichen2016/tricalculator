//! Edition-aware Wizard Arcane School / Prohibited vs. 2-Slot Opposition School types.
//!
//! Public types live in `crate::magic::schools` (re-exported from `crate::magic`)
//! so `impl Engine` methods in `arcane/wizard_specialization.rs` expose cleanly
//! typed public APIs without touching `lib.rs`.

use crate::{CharacterDraft, EngineError, EngineResult};
use pcgen_engine_core::play_queries::wizard_specialization::canonical;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// `draft.choices` key storing a PF1 Wizard's Arcane School (`"Universalist"` or one of the 8 schools).
pub const PF1_WIZARD_SCHOOL_CHOICE_KEY: &str = "pf1.wizard.arcane_school";

/// `draft.choices` key storing a PF1 Wizard's comma-separated opposition schools (2 distinct schools).
pub const PF1_WIZARD_OPPOSITION_CHOICE_KEY: &str = "pf1.wizard.opposition_schools";

/// Edition policy governing Wizard school specialization restrictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WizardSchoolPolicy {
    /// D&D 3.0 / 3.5e: prohibited schools cannot be learned, prepared, cast, or
    /// triggered from wands/staves; Divination specialists ban 1 school (never Divination),
    /// other specialists ban 2 schools; Spellcraft penalty is -5.
    Dnd35Prohibited,
    /// PF1 Core / Unchained: Universalist has 0 opposition schools; ANY Arcane School
    /// specialist (including Divination) selects 2 distinct opposition schools (excluding
    /// their specialty, and Divination MAY be chosen as an opposition school). Spells from
    /// opposition schools remain castable but consume **2 spell slots** of that level to
    /// prepare, cannot fill Arcane School bonus slots, and impose -4 on crafting/Spellcraft.
    Pf1OppositionTwoSlot,
}

/// Resolved school access rules for a Wizard casting or preparing a spell of `school`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardSchoolAccess {
    pub policy: WizardSchoolPolicy,
    pub school: String,
    pub is_specialty: bool,
    pub is_prohibited_or_opposition: bool,
    /// Whether the Wizard may prepare and cast spells from this school.
    pub allowed: bool,
    /// Number of slots required to prepare one spell of this school (`0` if blocked,
    /// `1` normally, `2` for a PF1 opposition school).
    pub preparation_slot_cost: u32,
    /// Whether this school may occupy the specialist's bonus school slot.
    pub allowed_in_school_bonus_slot: bool,
    /// Edition-exact Spellcraft / item-crafting modifier (`+2` specialty, `-5` 3.5e prohibited,
    /// `-4` PF1 opposition, `0` neutral).
    pub spellcraft_modifier: i32,
}

/// Validate and parse PF1 Arcane School & opposition school entries from `draft.choices`.
///
/// Returns `Ok(None)` when no PF1 school selection has been recorded in `draft.choices`.
pub fn parse_pf1_wizard_school_choices(
    draft: &CharacterDraft,
) -> EngineResult<Option<(Option<String>, Vec<String>)>> {
    let raw_school = draft
        .choices
        .get(PF1_WIZARD_SCHOOL_CHOICE_KEY)
        .map(|s| s.trim());
    let raw_oppositions = draft
        .choices
        .get(PF1_WIZARD_OPPOSITION_CHOICE_KEY)
        .map(|s| s.trim());
    if raw_school.is_none() && raw_oppositions.is_none() {
        return Ok(None);
    }

    let specialty = match raw_school {
        None | Some("") => None,
        Some(value) if value.eq_ignore_ascii_case("Universalist") => None,
        Some(value) => Some(canonical(value)?),
    };

    let mut oppositions = Vec::new();
    if let Some(raw) = raw_oppositions {
        if !raw.is_empty() {
            for part in raw.split(',') {
                let trimmed = part.trim();
                if !trimmed.is_empty() {
                    oppositions.push(canonical(trimmed)?);
                }
            }
        }
    }

    validate_pf1_school_selection(specialty.as_deref(), &oppositions)?;
    Ok(Some((specialty, oppositions)))
}

/// Validate PF1 Arcane School selection invariants:
/// - Universalist (`specialty.is_none()`): must have 0 opposition schools.
/// - Any Arcane School specialist (including Divination): must have exactly 2 distinct
///   opposition schools, neither matching the chosen specialty (Divination MAY be opposed).
pub fn validate_pf1_school_selection(
    specialty: Option<&str>,
    oppositions: &[String],
) -> EngineResult<()> {
    let required = if specialty.is_some() { 2 } else { 0 };
    let unique: BTreeSet<&str> = oppositions.iter().map(String::as_str).collect();
    if oppositions.len() != required || unique.len() != required {
        return Err(EngineError::rule_failure(
            "PF1 Universalist Wizards choose 0 opposition schools; every Arcane School specialist (including Divination) must choose exactly 2 distinct opposition schools",
        ));
    }
    if let Some(spec) = specialty {
        if oppositions.iter().any(|opp| opp.eq_ignore_ascii_case(spec)) {
            return Err(EngineError::rule_failure(
                "A PF1 Arcane School specialist cannot choose their own specialty school as an opposition school",
            ));
        }
    }
    Ok(())
}

/// Edition-resolved defensive Concentration check outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcentrationCheckOutcome {
    pub lens: pcgen_core::rule_lens::ConcentrationLens,
    pub die: u32,
    pub bonus: i64,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
    pub combat_casting_bonus: i64,
}
