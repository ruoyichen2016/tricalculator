//! Stateless lifts for BAB/save progression grades, container kinds, and DR bypass formulas.

use super::skills::SourceDialect;
use crate::books::entity_schema::{TomlClassKind, TomlDamageReduction};
use crate::error::ImportError;
use pcgen_core::abstract_values::{BabGrade, BypassFormula, ContainerKind, SaveGrade};
use pcgen_core::{AttackProgression, Predicate, SaveProgression};
use serde::{Deserialize, Serialize};

/// Coordinate-free lifted damage reduction entry with Boolean [`BypassFormula`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftedDamageReduction {
    pub amount: u32,
    pub bypass: BypassFormula,
    pub condition: Option<Predicate>,
    pub source_dialect: SourceDialect,
}

/// Lift an authored [`AttackProgression`] into symbolic [`BabGrade`].
pub const fn lift_bab_grade(progression: AttackProgression) -> Option<BabGrade> {
    match progression {
        AttackProgression::Full => Some(BabGrade::Full),
        AttackProgression::ThreeQuarter => Some(BabGrade::Medium),
        AttackProgression::Half => Some(BabGrade::Poor),
        AttackProgression::Custom | AttackProgression::None => None,
    }
}

/// Project a symbolic [`BabGrade`] back to [`AttackProgression`].
pub const fn project_bab_grade(grade: BabGrade) -> AttackProgression {
    match grade {
        BabGrade::Full => AttackProgression::Full,
        BabGrade::Medium => AttackProgression::ThreeQuarter,
        BabGrade::Poor => AttackProgression::Half,
    }
}

/// Lift an authored [`SaveProgression`] into symbolic [`SaveGrade`].
pub const fn lift_save_grade(progression: SaveProgression) -> Option<SaveGrade> {
    match progression {
        SaveProgression::Good => Some(SaveGrade::Good),
        SaveProgression::Poor => Some(SaveGrade::Poor),
        SaveProgression::None => None,
    }
}

/// Project a symbolic [`SaveGrade`] back to [`SaveProgression`].
pub const fn project_save_grade(grade: SaveGrade) -> SaveProgression {
    match grade {
        SaveGrade::Good => SaveProgression::Good,
        SaveGrade::Poor => SaveProgression::Poor,
    }
}

/// Lift an authored [`TomlClassKind`] into abstract [`ContainerKind`].
pub const fn lift_container_kind(kind: TomlClassKind) -> ContainerKind {
    match kind {
        TomlClassKind::Base | TomlClassKind::Npc | TomlClassKind::RacialParagon => {
            ContainerKind::BaseClass
        }
        TomlClassKind::Prestige => ContainerKind::PrestigeClass,
        TomlClassKind::MonsterProgression => ContainerKind::RacialHd,
    }
}

fn normalize_bypass_atom(dialect: SourceDialect, raw: &str) -> BypassFormula {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "-" || trimmed == "—" {
        return BypassFormula::Untyped;
    }
    if dialect != SourceDialect::Dnd30 {
        if let Some(migrated) = migrate_30_enhancement_atom(&trimmed) {
            return migrated;
        }
    }
    let normalized = match trimmed.as_str() {
        "law" => "lawful".to_string(),
        "chaos" => "chaotic".to_string(),
        "cold iron" => "cold_iron".to_string(),
        other => other.split_whitespace().collect::<Vec<_>>().join("_"),
    };
    BypassFormula::atom(normalized)
}

fn migrate_30_enhancement_atom(atom: &str) -> Option<BypassFormula> {
    match atom {
        "+1" => Some(BypassFormula::atom("magic")),
        "+2" => Some(BypassFormula::All(vec![
            BypassFormula::atom("magic"),
            BypassFormula::Any(vec![
                BypassFormula::atom("silver"),
                BypassFormula::atom("cold_iron"),
            ]),
        ])),
        "+3" => Some(BypassFormula::Any(vec![
            BypassFormula::atom("adamantine"),
            BypassFormula::atom("alignment"),
        ])),
        "+4" => Some(BypassFormula::All(vec![
            BypassFormula::atom("adamantine"),
            BypassFormula::atom("alignment"),
        ])),
        "+5" => Some(BypassFormula::atom("epic")),
        _ => None,
    }
}

/// Convert any 3.0e `+N` enhancement bypass atoms inside a [`BypassFormula`] into
/// their 3.5e / PF1 equivalents per WotC's official 3.5e Update Booklet.
pub fn normalize_dr_30_to_35(formula: &BypassFormula) -> BypassFormula {
    match formula {
        BypassFormula::Untyped => BypassFormula::Untyped,
        BypassFormula::Atom(atom) => {
            migrate_30_enhancement_atom(atom).unwrap_or_else(|| BypassFormula::Atom(atom.clone()))
        }
        BypassFormula::All(items) => {
            BypassFormula::All(items.iter().map(normalize_dr_30_to_35).collect())
        }
        BypassFormula::Any(items) => {
            BypassFormula::Any(items.iter().map(normalize_dr_30_to_35).collect())
        }
    }
}

fn split_keyword_ci<'a>(text: &'a str, keyword: &str) -> Vec<&'a str> {
    let lower = text.to_ascii_lowercase();
    let needle = format!(" {keyword} ");
    let mut parts = Vec::new();
    let mut start = 0usize;
    while let Some(offset) = lower[start..].find(&needle) {
        let split_at = start + offset;
        let segment = text[start..split_at].trim().trim_end_matches(',').trim();
        if !segment.is_empty() {
            parts.push(segment);
        }
        start = split_at + needle.len();
    }
    let tail = text[start..].trim().trim_start_matches(',').trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn parse_conjunction(dialect: SourceDialect, clause: &str) -> BypassFormula {
    let and_parts = split_keyword_ci(clause, "and");
    let mut atoms = Vec::new();
    for part in and_parts {
        for sub in part.split(',') {
            let trimmed = sub.trim();
            if !trimmed.is_empty() {
                atoms.push(normalize_bypass_atom(dialect, trimmed));
            }
        }
    }
    match atoms.len() {
        0 => BypassFormula::Untyped,
        1 => atoms.into_iter().next().unwrap_or(BypassFormula::Untyped),
        _ => BypassFormula::All(atoms),
    }
}

/// Parse an authored DR string (e.g. `"10/cold iron and good"`, `"15/+2"`, `"5/-"`)
/// into `(amount, BypassFormula)` under `dialect`.
pub fn parse_dr_formula(
    dialect: SourceDialect,
    raw: &str,
) -> Result<(u32, BypassFormula), ImportError> {
    let trimmed = raw.trim();
    let Some((amt_str, bypass_str)) = trimmed.split_once('/') else {
        return Err(ImportError::validation(format!(
            "invalid damage reduction '{raw}': expected '<amount>/<bypass>'"
        )));
    };
    let amount: u32 = amt_str.trim().parse().map_err(|_| {
        ImportError::validation(format!(
            "invalid damage reduction amount '{}' in '{raw}'",
            amt_str.trim()
        ))
    })?;

    let bypass_clean = bypass_str.trim();
    if bypass_clean.is_empty() || bypass_clean == "-" || bypass_clean == "—" {
        return Ok((amount, BypassFormula::Untyped));
    }

    let or_clauses = split_keyword_ci(bypass_clean, "or");
    let parsed_clauses: Vec<BypassFormula> = or_clauses
        .into_iter()
        .map(|clause| parse_conjunction(dialect, clause))
        .collect();

    let formula = match parsed_clauses.len() {
        0 => BypassFormula::Untyped,
        1 => parsed_clauses
            .into_iter()
            .next()
            .unwrap_or(BypassFormula::Untyped),
        _ => BypassFormula::Any(parsed_clauses),
    };
    Ok((amount, formula))
}

/// Lift an authored [`TomlDamageReduction`] into a coordinate-free [`LiftedDamageReduction`].
pub fn lift_damage_reduction(
    dialect: SourceDialect,
    dr: &TomlDamageReduction,
) -> Result<LiftedDamageReduction, ImportError> {
    let (raw, condition) = match dr {
        TomlDamageReduction::Simple(val) => (val.as_str(), None),
        TomlDamageReduction::Conditional { value, condition } => {
            (value.as_str(), condition.clone())
        }
    };
    let (amount, bypass) = parse_dr_formula(dialect, raw)?;
    Ok(LiftedDamageReduction {
        amount,
        bypass,
        condition,
        source_dialect: dialect,
    })
}

fn format_bypass_formula(formula: &BypassFormula) -> String {
    match formula {
        BypassFormula::Untyped => "-".to_string(),
        BypassFormula::Atom(atom) => atom.replace('_', " "),
        BypassFormula::All(items) => items
            .iter()
            .map(format_bypass_formula)
            .collect::<Vec<_>>()
            .join(" and "),
        BypassFormula::Any(items) => items
            .iter()
            .map(format_bypass_formula)
            .collect::<Vec<_>>()
            .join(" or "),
    }
}

/// Project a [`LiftedDamageReduction`] back into canonical `<amount>/<bypass>` text for `dialect`.
pub fn project_damage_reduction(dialect: SourceDialect, dr: &LiftedDamageReduction) -> String {
    let effective = if dialect == SourceDialect::Dnd30 {
        dr.bypass.clone()
    } else {
        normalize_dr_30_to_35(&dr.bypass)
    };
    format!("{}/{}", dr.amount, format_bypass_formula(&effective))
}
