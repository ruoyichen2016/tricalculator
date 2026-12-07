//! Legacy ancestry, creature-body, and template inheritance upcasters.
//!
//! Designed as a dedicated, extensible module so template and racial-trait
//! inheritance rules evolve cleanly without modifying `pcgen-save-migrate/src/lib.rs`
//! or any core/builder crate.

use crate::error::{MigrateError, MigrateResult};
use pcgen_builder::BuilderError;
use pcgen_core::creature_body::AcquiredTemplateStep;
use pcgen_core::CoreError;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// Upcast legacy ancestry and template indicators on a serialized
/// `CharacterDraft` JSON map into canonical current-schema fields.
///
/// - Validates and normalizes `race_id`, `templates`, `acquired_templates`, and
///   `racial_trait_patches`, failing closed on malformed JSON types or invalid
///   acquisition levels (`0`).
/// - Deduplicates overlapping legacy `templates` against authoritative
///   chronological `acquired_templates`.
/// - Hydrates legacy `class_play.divine.necromancy.lich = true` (wire path
///   `class_play.necromancy.lich`) idempotently into `acquired_templates` as
///   `Lich` at the character's total level when `"Lich"` is not already present
///   in either `templates` or `acquired_templates`.
///
/// Returns the list of migrated legacy field descriptors.
pub fn upcast_legacy_ancestry_and_templates(
    draft: &mut Map<String, Value>,
) -> MigrateResult<Vec<String>> {
    let mut migrated = Vec::new();

    normalize_race_id(draft, &mut migrated)?;
    normalize_racial_trait_patches(draft, &mut migrated)?;

    let (mut templates, had_templates, mut templates_changed) =
        parse_and_normalize_templates(draft)?;
    let (mut acquired, had_acquired, mut acquired_changed) =
        parse_and_normalize_acquired_templates(draft)?;

    if deduplicate_templates_against_acquired(&mut templates, &acquired) {
        templates_changed = true;
        migrated.push("character.templates_dedup".to_string());
    }

    if let Some((path, is_lich)) = extract_legacy_lich_flag(draft)? {
        if is_lich {
            let already_lich = templates
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case("Lich"))
                || acquired
                    .iter()
                    .any(|step| step.template_id.eq_ignore_ascii_case("Lich"));
            if !already_lich {
                let total_level = draft_total_level(draft);
                acquired.push(AcquiredTemplateStep {
                    template_id: "Lich".to_string(),
                    acquired_at_level: total_level,
                });
                sort_acquired_templates(&mut acquired);
                acquired_changed = true;
                migrated.push(path);
            }
        }
    }

    if templates_changed {
        if !templates.is_empty() || had_templates {
            draft.insert("templates".to_string(), serde_json::to_value(&templates)?);
        }
        if !migrated
            .iter()
            .any(|item| item == "character.templates_dedup")
            && !migrated.iter().any(|item| item == "character.templates")
        {
            migrated.push("character.templates".to_string());
        }
    }

    if acquired_changed && (!acquired.is_empty() || had_acquired) {
        draft.insert(
            "acquired_templates".to_string(),
            serde_json::to_value(&acquired)?,
        );
    }

    Ok(migrated)
}

fn normalize_race_id(
    draft: &mut Map<String, Value>,
    migrated: &mut Vec<String>,
) -> MigrateResult<()> {
    let Some(raw_race) = draft.get("race_id").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let race_str: String = serde_json::from_value(raw_race.clone()).map_err(|source| {
        MigrateError::MalformedLegacyField {
            path: "character.race_id".to_string(),
            source,
        }
    })?;
    let trimmed = race_str.trim();
    if trimmed != race_str {
        draft.insert("race_id".to_string(), Value::String(trimmed.to_string()));
        migrated.push("character.race_id".to_string());
    }
    Ok(())
}

fn normalize_racial_trait_patches(
    draft: &mut Map<String, Value>,
    migrated: &mut Vec<String>,
) -> MigrateResult<()> {
    let Some(raw_patches) = draft.get("racial_trait_patches").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let parsed: Vec<String> = serde_json::from_value(raw_patches.clone()).map_err(|source| {
        MigrateError::MalformedLegacyField {
            path: "character.racial_trait_patches".to_string(),
            source,
        }
    })?;
    let mut normalized = Vec::with_capacity(parsed.len());
    let mut seen = BTreeSet::new();
    for raw in &parsed {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_ascii_lowercase()) {
            normalized.push(trimmed.to_string());
        }
    }
    if normalized != parsed {
        draft.insert(
            "racial_trait_patches".to_string(),
            serde_json::to_value(&normalized)?,
        );
        migrated.push("character.racial_trait_patches".to_string());
    }
    Ok(())
}

fn parse_and_normalize_templates(
    draft: &Map<String, Value>,
) -> MigrateResult<(Vec<String>, bool, bool)> {
    let Some(raw) = draft.get("templates").filter(|v| !v.is_null()) else {
        return Ok((Vec::new(), false, false));
    };
    let parsed: Vec<String> = serde_json::from_value(raw.clone()).map_err(|source| {
        MigrateError::MalformedLegacyField {
            path: "character.templates".to_string(),
            source,
        }
    })?;
    let mut normalized = Vec::with_capacity(parsed.len());
    let mut seen = BTreeSet::new();
    for raw_name in &parsed {
        let trimmed = raw_name.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_ascii_lowercase()) {
            normalized.push(trimmed.to_string());
        }
    }
    let changed = normalized != parsed;
    Ok((normalized, true, changed))
}

fn parse_and_normalize_acquired_templates(
    draft: &Map<String, Value>,
) -> MigrateResult<(Vec<AcquiredTemplateStep>, bool, bool)> {
    let Some(raw) = draft.get("acquired_templates").filter(|v| !v.is_null()) else {
        return Ok((Vec::new(), false, false));
    };
    let parsed: Vec<AcquiredTemplateStep> =
        serde_json::from_value(raw.clone()).map_err(|source| {
            MigrateError::MalformedLegacyField {
                path: "character.acquired_templates".to_string(),
                source,
            }
        })?;
    let mut normalized: Vec<AcquiredTemplateStep> = Vec::with_capacity(parsed.len());
    for step in &parsed {
        let trimmed = step.template_id.trim();
        if trimmed.is_empty() {
            return Err(MigrateError::Builder(BuilderError::Core(
                CoreError::invalid_input(
                    "character.acquired_templates entry has empty template_id",
                ),
            )));
        }
        if step.acquired_at_level == 0 {
            return Err(MigrateError::Builder(BuilderError::InvalidLevel(0)));
        }
        if let Some(existing) = normalized
            .iter_mut()
            .find(|item| item.template_id.eq_ignore_ascii_case(trimmed))
        {
            existing.acquired_at_level = existing.acquired_at_level.min(step.acquired_at_level);
        } else {
            normalized.push(AcquiredTemplateStep {
                template_id: trimmed.to_string(),
                acquired_at_level: step.acquired_at_level,
            });
        }
    }
    sort_acquired_templates(&mut normalized);
    let changed = normalized != parsed;
    Ok((normalized, true, changed))
}

fn deduplicate_templates_against_acquired(
    templates: &mut Vec<String>,
    acquired: &[AcquiredTemplateStep],
) -> bool {
    if templates.is_empty() || acquired.is_empty() {
        return false;
    }
    let before = templates.len();
    templates.retain(|tmpl| {
        !acquired
            .iter()
            .any(|step| step.template_id.eq_ignore_ascii_case(tmpl))
    });
    templates.len() != before
}

fn extract_legacy_lich_flag(draft: &Map<String, Value>) -> MigrateResult<Option<(String, bool)>> {
    let Some(cp) = draft.get("class_play").and_then(Value::as_object) else {
        return Ok(None);
    };
    if let Some(raw_lich) = cp
        .get("necromancy")
        .and_then(Value::as_object)
        .and_then(|nec| nec.get("lich"))
        .filter(|val| !val.is_null())
    {
        let is_lich: bool = serde_json::from_value(raw_lich.clone()).map_err(|source| {
            MigrateError::MalformedLegacyField {
                path: "class_play.necromancy.lich".to_string(),
                source,
            }
        })?;
        return Ok(Some(("class_play.necromancy.lich".to_string(), is_lich)));
    }
    if let Some(raw_lich) = cp
        .get("divine")
        .and_then(Value::as_object)
        .and_then(|div| div.get("necromancy"))
        .and_then(Value::as_object)
        .and_then(|nec| nec.get("lich"))
        .filter(|val| !val.is_null())
    {
        let is_lich: bool = serde_json::from_value(raw_lich.clone()).map_err(|source| {
            MigrateError::MalformedLegacyField {
                path: "class_play.divine.necromancy.lich".to_string(),
                source,
            }
        })?;
        return Ok(Some((
            "class_play.divine.necromancy.lich".to_string(),
            is_lich,
        )));
    }
    Ok(None)
}

fn draft_total_level(draft: &Map<String, Value>) -> u32 {
    let count = draft
        .get("advancement")
        .and_then(Value::as_array)
        .map(|frames| frames.len() as u32)
        .unwrap_or(0);
    count.max(1)
}

fn sort_acquired_templates(acquired: &mut [AcquiredTemplateStep]) {
    acquired.sort_by(|left, right| {
        left.acquired_at_level
            .cmp(&right.acquired_at_level)
            .then_with(|| {
                left.template_id
                    .to_ascii_lowercase()
                    .cmp(&right.template_id.to_ascii_lowercase())
            })
    });
}
