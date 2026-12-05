//! Discrete Derivative Auto-Splitter (`Delta(k) = f(k) - f(k-1)`).
//!
//! Automatically decomposes cumulative class progression expressions across authored
//! TOML sourcebooks into per-level incremental slot grants and milestone ticks, with
//! exact boundary condition `f(0) = 0` so `sum_{j <= k} Delta(j) == f(k)` for every
//! class level `k in 1..=max_level`.

use crate::books::entity_schema::TomlClass;
use crate::error::ImportError;
use pcgen_core::coords::SlotPath;
use pcgen_core::formula_vocab::class_level_variable;
use pcgen_core::EffectAction;
use pcgen_formula::{Formula, Value, VariableResolver};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Single non-zero discrete derivative tick at class level `level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LevelDelta {
    pub level: u32,
    pub delta: i64,
    pub cumulative: i64,
}

/// Decomposition of a class progression expression across `1..=max_level`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgressionDecomposition {
    /// Pure single-class cumulative expression `f(k)` split via `Delta(k) = f(k) - f(k-1)`.
    Incremental {
        ticks: Vec<LevelDelta>,
        is_monotone: bool,
        is_unit_schedule: bool,
        is_milestone_flag: bool,
    },
    /// Constant progression independent of class level (`f(k) = value` for all `k >= 1`).
    Constant { value: i64 },
    /// Expression references external runtime variables beyond the class's own level
    /// (e.g. `CHA`, `INT`, `CharacterLevel`), with optional threshold activation level.
    Dynamic {
        external_vars: Vec<String>,
        activation_level: Option<u32>,
    },
}

/// One auto-split progression track attached to a class `SlotPath`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitClassTrack {
    pub slot_path: SlotPath,
    pub track_name: String,
    pub target: String,
    pub source_expression: String,
    pub max_level: u32,
    pub decomposition: ProgressionDecomposition,
}

struct MapResolver<'a>(&'a BTreeMap<String, Value>);

impl VariableResolver for MapResolver<'_> {
    fn resolve(&self, name: &str) -> Option<Value> {
        self.0.get(name).cloned()
    }
}

pub(crate) fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut last_sep = true;
    for ch in text.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_sep = false;
        } else if !last_sep {
            out.push('_');
            last_sep = true;
        }
    }
    let trimmed = out.trim_end_matches('_');
    if trimmed.is_empty() {
        "unnamed".to_string()
    } else {
        trimmed.to_string()
    }
}

fn snake_class_var(class_id: &str) -> String {
    let snake: String = class_id
        .trim()
        .chars()
        .filter(|c| *c != '\'')
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("ClassLevel_{snake}")
}

fn class_level_aliases(class_id: &str) -> BTreeSet<String> {
    let mut aliases = BTreeSet::new();
    aliases.insert(class_level_variable(class_id));
    aliases.insert(snake_class_var(class_id));
    if class_id.contains('\'') {
        aliases.insert(class_level_variable(&class_id.replace('\'', "")));
    }
    aliases
}

/// Build the legacy unescaped `ClassLevel_*` spelling where `-` and `.` were left
/// literal instead of hex-escaped (`_2d` / `_2e`), matching authored TOML formulas such
/// as `ClassLevel_ghost-faced_20killer` and `ClassLevel_blackguard_20_283.0e_29`.
fn legacy_unescaped_class_var(class_id: &str) -> String {
    let mut out = String::from("ClassLevel_");
    for ch in class_id.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
            out.push_str(&format!("{:x}", ch as u32));
        }
    }
    out
}

/// Normalize authored TOML `ClassLevel_*` tokens that contain unescaped `-` or `.`
/// characters from `class_id` to canonical [`class_level_variable`] tokens before
/// invoking `pcgen_formula::Formula::parse`, without ever touching arithmetic `-`.
fn sanitize_class_level_tokens(class_id: &str, expression: &str) -> String {
    let canonical = class_level_variable(class_id);
    let legacy = legacy_unescaped_class_var(class_id);
    if legacy != canonical && expression.contains(&legacy) {
        expression.replace(&legacy, &canonical)
    } else {
        expression.to_string()
    }
}

fn eval_as_i64(formula: &Formula, vars: &BTreeMap<String, Value>) -> Result<i64, ImportError> {
    let value = formula.eval(&MapResolver(vars)).map_err(|err| {
        ImportError::validation(format!(
            "failed evaluating progression '{}': {err}",
            formula.source
        ))
    })?;
    let num = value.as_f64();
    if matches!(value, Value::String(_)) || !num.is_finite() {
        return Err(ImportError::validation(format!(
            "progression '{}' produced non-numeric value '{value}'",
            formula.source
        )));
    }
    Ok(num.floor() as i64)
}

fn detect_dynamic_activation_level(
    formula: &Formula,
    class_vars: &[String],
    external_vars: &[String],
    max_level: u32,
) -> Option<u32> {
    if class_vars.is_empty() || max_level == 0 {
        return None;
    }
    let mut vars = BTreeMap::new();
    for ext in external_vars {
        vars.insert(ext.clone(), Value::Float(10.0));
    }
    for cv in class_vars {
        vars.insert(cv.clone(), Value::Float(0.0));
    }
    let at_zero = eval_as_i64(formula, &vars).ok()?;
    if at_zero != 0 {
        return Some(1);
    }
    for level in 1..=max_level {
        for cv in class_vars {
            vars.insert(cv.clone(), Value::Float(f64::from(level)));
        }
        if eval_as_i64(formula, &vars).ok()? != 0 {
            return Some(level);
        }
    }
    None
}

/// Decompose a cumulative class progression expression `f(k)` over `1..=max_level`
/// via its discrete derivative `Delta(k) = f(k) - f(k-1)` with `f(0) = 0`.
pub fn split_progression_expression(
    class_id: &str,
    max_level: u32,
    expression: &str,
) -> Result<ProgressionDecomposition, ImportError> {
    let sanitized = sanitize_class_level_tokens(class_id, expression);
    let formula = Formula::parse(&sanitized).map_err(|err| {
        ImportError::validation(format!(
            "class '{class_id}': invalid progression formula '{expression}': {err}"
        ))
    })?;

    let aliases = class_level_aliases(class_id);
    let used_vars = formula.variables();
    let mut class_vars = Vec::new();
    let mut external_vars = Vec::new();

    for var in used_vars {
        if aliases.contains(&var) {
            class_vars.push(var);
        } else {
            external_vars.push(var);
        }
    }

    if !external_vars.is_empty() {
        let activation_level =
            detect_dynamic_activation_level(&formula, &class_vars, &external_vars, max_level);
        return Ok(ProgressionDecomposition::Dynamic {
            external_vars,
            activation_level,
        });
    }

    if class_vars.is_empty() {
        let value = eval_as_i64(&formula, &BTreeMap::new())?;
        return Ok(ProgressionDecomposition::Constant { value });
    }

    let mut ticks = Vec::new();
    let mut prev = 0i64;
    let mut vars = BTreeMap::new();
    for level in 1..=max_level {
        for cv in &class_vars {
            vars.insert(cv.clone(), Value::Float(f64::from(level)));
        }
        let val = eval_as_i64(&formula, &vars)?;
        let delta = val.saturating_sub(prev);
        if delta != 0 {
            ticks.push(LevelDelta {
                level,
                delta,
                cumulative: val,
            });
        }
        prev = val;
    }

    let is_monotone = ticks.iter().all(|tick| tick.delta > 0);
    let is_unit_schedule = !ticks.is_empty() && ticks.iter().all(|tick| tick.delta == 1);
    let is_milestone_flag = ticks.len() == 1 && ticks[0].delta == 1 && ticks[0].cumulative == 1;

    Ok(ProgressionDecomposition::Incremental {
        ticks,
        is_monotone,
        is_unit_schedule,
        is_milestone_flag,
    })
}

/// Reconstruct the cumulative progression value at `level` by summing `Delta(j)` for `j <= level`.
pub fn reconstruct_cumulative(decomposition: &ProgressionDecomposition, level: u32) -> Option<i64> {
    if level == 0 {
        return Some(0);
    }
    match decomposition {
        ProgressionDecomposition::Incremental { ticks, .. } => {
            let sum = ticks
                .iter()
                .filter(|tick| tick.level <= level)
                .fold(0i64, |acc, tick| acc.saturating_add(tick.delta));
            Some(sum)
        }
        ProgressionDecomposition::Constant { value } => Some(*value),
        ProgressionDecomposition::Dynamic { .. } => None,
    }
}

/// Evaluate a pure single-class expression directly at `level` (for verifying `sum Delta == f`).
pub fn evaluate_class_expression_at(
    class_id: &str,
    expression: &str,
    level: u32,
) -> Result<i64, ImportError> {
    let sanitized = sanitize_class_level_tokens(class_id, expression);
    let formula = Formula::parse(&sanitized).map_err(|err| {
        ImportError::validation(format!(
            "class '{class_id}': invalid progression formula '{expression}': {err}"
        ))
    })?;
    let aliases = class_level_aliases(class_id);
    let mut vars = BTreeMap::new();
    for var in formula.variables() {
        if aliases.contains(&var) {
            vars.insert(var, Value::Float(f64::from(level)));
        }
    }
    eval_as_i64(&formula, &vars)
}

fn split_level_schedule(
    class_slug: &str,
    kind_segment: &str,
    id: &str,
    levels: &[u32],
    max_level: u32,
) -> SplitClassTrack {
    let mut sorted = levels.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut cumulative = 0i64;
    let mut ticks = Vec::with_capacity(sorted.len());
    for lvl in sorted {
        if lvl >= 1 && lvl <= max_level {
            cumulative += 1;
            ticks.push(LevelDelta {
                level: lvl,
                delta: 1,
                cumulative,
            });
        }
    }
    let is_unit_schedule = !ticks.is_empty();
    let is_milestone_flag = ticks.len() == 1;
    SplitClassTrack {
        slot_path: SlotPath::new(format!(
            "features.{class_slug}.{kind_segment}.{}",
            slugify(id)
        )),
        track_name: id.to_string(),
        target: format!("{kind_segment}:{id}"),
        source_expression: format!("levels:{levels:?}"),
        max_level,
        decomposition: ProgressionDecomposition::Incremental {
            ticks,
            is_monotone: true,
            is_unit_schedule,
            is_milestone_flag,
        },
    }
}

/// Auto-split all cumulative formula progressions, feat pools, and bonus-feat tracks on `cls`.
pub fn split_class_progressions(cls: &TomlClass) -> Result<Vec<SplitClassTrack>, ImportError> {
    let class_slug = slugify(&cls.id);
    let mut tracks = Vec::new();

    for effect in &cls.effects {
        match &effect.action {
            EffectAction::DefineVariable { name, expression } => {
                let decomposition =
                    split_progression_expression(&cls.id, cls.max_level, expression)?;
                tracks.push(SplitClassTrack {
                    slot_path: SlotPath::new(format!(
                        "features.{class_slug}.var.{}",
                        slugify(name)
                    )),
                    track_name: name.clone(),
                    target: format!("VAR.{name}"),
                    source_expression: expression.clone(),
                    max_level: cls.max_level,
                    decomposition,
                });
            }
            EffectAction::ModifyVariable {
                names, expression, ..
            } => {
                let decomposition =
                    split_progression_expression(&cls.id, cls.max_level, expression)?;
                for name in names {
                    tracks.push(SplitClassTrack {
                        slot_path: SlotPath::new(format!(
                            "features.{class_slug}.var_mod.{}",
                            slugify(name)
                        )),
                        track_name: name.clone(),
                        target: format!("VAR.{name}"),
                        source_expression: expression.clone(),
                        max_level: cls.max_level,
                        decomposition: decomposition.clone(),
                    });
                }
            }
            EffectAction::ModifyFormula {
                target, expression, ..
            } => {
                let decomposition =
                    split_progression_expression(&cls.id, cls.max_level, expression)?;
                tracks.push(SplitClassTrack {
                    slot_path: SlotPath::new(format!(
                        "features.{class_slug}.formula.{}",
                        slugify(target)
                    )),
                    track_name: target.clone(),
                    target: target.clone(),
                    source_expression: expression.clone(),
                    max_level: cls.max_level,
                    decomposition,
                });
            }
            _ => {}
        }
    }

    for pool in &cls.feat_pools {
        tracks.push(split_level_schedule(
            &class_slug,
            "feat_pool",
            &pool.id,
            &pool.levels,
            cls.max_level,
        ));
    }
    for track in &cls.bonus_feat_tracks {
        tracks.push(split_level_schedule(
            &class_slug,
            "bonus_feat",
            &track.id,
            &track.levels,
            cls.max_level,
        ));
    }

    Ok(tracks)
}
