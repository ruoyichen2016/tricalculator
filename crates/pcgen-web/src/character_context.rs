//! Resolve a saved character and its current rules through one shared load path.
use super::*;
#[derive(Default, Deserialize)]
pub(super) struct CharacterQuery {
    #[serde(default)]
    pub id: String,
}
pub(super) fn load(
    state: &AppState,
    id: &str,
) -> Result<(NativeSaveEnvelope, Arc<Engine>), String> {
    let mut envelope = state.repository.load(id).map_err(|e| e.to_string())?;
    envelope.character.refresh_build_projection()?;
    let pcc = envelope
        .pcc
        .as_deref()
        .ok_or("The character has no rule database")?;
    let engine = cached_engine(state, &super::resolve_rule_path(&state.config, pcc))?;
    envelope.rules_fingerprint = engine.pack.header.rules_fingerprint.clone();
    envelope.data_ref = engine.pack.header.data_ref.clone();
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
            && !c
                .type_tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case("Monster") || t.eq_ignore_ascii_case("MonsterProgression"))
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
        .pack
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
                .pack
                .classes
                .get(&l.class_id)
                .is_some_and(|c| c.spellcasting_ability.is_some() && !c.is_prestige)
        })
        .or_else(|| {
            levels.iter().find(|l| {
                engine.pack.classes.get(&l.class_id).is_some_and(|c| {
                    c.spellcasting_ability.is_some() && c.level_spellcaster_advance.is_empty()
                })
            })
        })
        .map(|l| l.class_id.clone())
        .unwrap_or_default()
}
