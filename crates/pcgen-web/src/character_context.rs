//! Resolve a saved character and its current rules through one shared load path.
use super::forms::{FormError, FormResult};
use super::*;
#[derive(Default, Deserialize)]
pub(super) struct CharacterQuery {
    #[serde(default)]
    pub id: String,
}
/// Load a saved character and its compiled rule engine.
///
/// Performs blocking repository and filesystem/rule-compilation I/O; callers must
/// invoke this only from inside `tokio::task::spawn_blocking`.
pub(super) fn load(state: &AppState, id: &str) -> FormResult<(NativeSaveEnvelope, Arc<Engine>)> {
    load_with_preloaded(state, id, None)
}

fn map_migrate_error(err: pcgen_save_migrate::MigrateError) -> FormError {
    match err {
        pcgen_save_migrate::MigrateError::Builder(builder_err) => FormError::from(builder_err),
        other => FormError::rule_data(other.to_string()),
    }
}

/// Preload a character's rule engine off the Tokio async executor and before
/// acquiring `mutation_lock` so cold rule compilations never stall writers.
pub(super) async fn preload_engine(
    state: &AppState,
    id: &str,
) -> FormResult<(PathBuf, Arc<Engine>)> {
    let state = state.clone();
    let id = id.to_string();
    tokio::task::spawn_blocking(move || {
        let envelope = pcgen_save_migrate::load_migrating(&state.repository, &id)
            .map_err(map_migrate_error)?;
        let pcc = envelope
            .pcc
            .as_deref()
            .ok_or_else(|| FormError::rule_data("The character has no rule database"))?;
        let resolved = super::resolve_rule_path(&state.config, pcc);
        let engine = cached_engine(&state, &resolved)?;
        Ok((resolved, engine))
    })
    .await
    .map_err(|error| FormError::rule_data(format!("blocking task failed: {error}")))?
}

/// Load a saved character inside `spawn_blocking`, reusing a preloaded engine
/// when the character's resolved rule path still matches.
pub(super) fn load_with_preloaded(
    state: &AppState,
    id: &str,
    preloaded: Option<&(PathBuf, Arc<Engine>)>,
) -> FormResult<(NativeSaveEnvelope, Arc<Engine>)> {
    let mut envelope =
        pcgen_save_migrate::load_migrating(&state.repository, id).map_err(map_migrate_error)?;
    envelope.character.refresh_build_projection()?;
    let pcc = envelope
        .pcc
        .as_deref()
        .ok_or_else(|| FormError::rule_data("The character has no rule database"))?;
    let resolved = super::resolve_rule_path(&state.config, pcc);
    let engine = match preloaded {
        Some((preloaded_path, preloaded_engine)) if *preloaded_path == resolved => {
            preloaded_engine.clone()
        }
        _ => cached_engine(state, &resolved)?,
    };
    envelope.rules_fingerprint = engine.pack().header.rules_fingerprint.clone();
    envelope.data_ref = engine.pack().header.data_ref.clone();
    Ok((envelope, engine))
}

pub(super) fn classes(engine: &Engine) -> Vec<&pcgen_core::ClassDefinition> {
    let is_playable_class = |c: &&pcgen_core::ClassDefinition| {
        !c.is_monster
            && !c.name.starts_with('<')
            && !c.name.starts_with("Ex ")
            && !c.name.starts_with("Ex-")
            && !c.name.starts_with("Companion (")
            && !c.name.contains("Spells (")
            && !c.type_tags.iter().any(|t| {
                t.eq_ignore_ascii_case("Monster") || t.eq_ignore_ascii_case("MonsterProgression")
            })
    };
    let native: Vec<_> = engine
        .classes_with_magic()
        .into_iter()
        .filter(is_playable_class)
        .collect();
    if !native.is_empty() {
        return native;
    }
    // Fallback for raw `.pcc` campaigns without native `ClassMagic` tables:
    // filter out monster racial HD pseudo-classes, companion carriers, ex-class states,
    // and hidden spell-list carriers so PC/Prestige class selection stays clean.
    engine
        .pack()
        .classes
        .values()
        .filter(is_playable_class)
        .filter(|c| {
            c.attack_progression != pcgen_core::AttackProgression::None
                || c.spellcasting_ability.is_some()
                || !c.level_spellcaster_advance.is_empty()
        })
        .collect()
}

pub(super) fn split_base_and_prestige<'a>(
    classes: &[&'a pcgen_core::ClassDefinition],
) -> (
    Vec<&'a pcgen_core::ClassDefinition>,
    Vec<&'a pcgen_core::ClassDefinition>,
) {
    let mut base: Vec<_> = classes.iter().copied().filter(|c| !c.is_prestige).collect();
    let mut prestige: Vec<_> = classes.iter().copied().filter(|c| c.is_prestige).collect();
    base.sort_by(|a, b| a.name.cmp(&b.name));
    prestige.sort_by(|a, b| a.name.cmp(&b.name));
    (base, prestige)
}

pub(super) fn first_casting_track(engine: &Engine, d: &pcgen_core::CharacterDraft) -> String {
    let levels = d.class_levels();
    levels
        .iter()
        .find(|l| {
            engine
                .pack()
                .classes
                .get(&l.class_id)
                .is_some_and(|c| c.spellcasting_ability.is_some() && !c.is_prestige)
        })
        .or_else(|| {
            levels.iter().find(|l| {
                engine.pack().classes.get(&l.class_id).is_some_and(|c| {
                    c.spellcasting_ability.is_some() && c.level_spellcaster_advance.is_empty()
                })
            })
        })
        .map(|l| l.class_id.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_builder::BuilderError;
    use pcgen_save_migrate::MigrateError;

    #[test]
    fn map_migrate_error_preserves_not_found_and_maps_schema_errors_to_rule_data() {
        let not_found = map_migrate_error(MigrateError::Builder(BuilderError::NotFound(
            "missing-hero".to_string(),
        )));
        assert!(matches!(not_found, FormError::NotFound(_)));

        let bad_schema = map_migrate_error(MigrateError::UnsupportedSchema {
            found: 99,
            min: 1,
            max: 3,
        });
        assert!(matches!(bad_schema, FormError::RuleData(_)));
    }
}
