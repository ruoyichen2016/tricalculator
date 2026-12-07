//! Legacy ancestry, creature-body, and template inheritance upcasters.
//!
//! Designed as a dedicated, extensible module so template and racial-trait
//! inheritance rules evolve cleanly without modifying `pcgen-save-migrate/src/lib.rs`
//! or any core/builder crate.

use crate::error::{MigrateError, MigrateResult};
use serde_json::{Map, Value};

/// Upcast legacy ancestry and template indicators on a serialized
/// `CharacterDraft` JSON map into canonical current-schema fields.
///
/// Currently inspects `class_play.necromancy.lich` (the wire path of flattened
/// `ClassPlay.divine.necromancy.lich`) and ensures `"Lich"` is recorded in
/// `templates` when set, failing closed on malformed legacy types.
/// Returns the list of migrated legacy field descriptors.
pub fn upcast_legacy_ancestry_and_templates(
    draft: &mut Map<String, Value>,
) -> MigrateResult<Vec<String>> {
    let mut migrated = Vec::new();
    if let Some(raw_lich) = draft
        .get("class_play")
        .and_then(Value::as_object)
        .and_then(|cp| cp.get("necromancy"))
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
        if is_lich && ensure_template_present(draft, "Lich")? {
            migrated.push("class_play.necromancy.lich".to_string());
        }
    }
    Ok(migrated)
}

fn ensure_template_present(
    draft: &mut Map<String, Value>,
    template_id: &str,
) -> MigrateResult<bool> {
    let mut templates: Vec<String> = match draft.get("templates") {
        Some(val) if !val.is_null() => serde_json::from_value(val.clone()).map_err(|source| {
            MigrateError::MalformedLegacyField {
                path: "character.templates".to_string(),
                source,
            }
        })?,
        _ => Vec::new(),
    };
    if templates
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(template_id))
    {
        return Ok(false);
    }
    templates.push(template_id.to_string());
    draft.insert("templates".to_string(), serde_json::to_value(&templates)?);
    Ok(true)
}
