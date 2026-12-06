//! Shared form-parsing helpers and dynamic injury/dispel field renderers backed by [`super::form_spec`].

use super::form_spec::FieldSpec;
use pcgen_core::build::DecisionStatus;
use pcgen_engine::EngineError;
use std::collections::BTreeMap;
use std::fmt;

/// Structured error returned by Web form execution handlers, preserving typed
/// [`EngineError`] variants and their [`DecisionStatus`] alongside ordinary
/// HTTP form parsing/validation messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormError {
    Engine(EngineError),
    Message(String),
}

pub(crate) type FormResult<T> = Result<T, FormError>;

impl FormError {
    /// Extract the structured [`DecisionStatus`] when this failure originated from `pcgen-engine`.
    pub(crate) fn decision_status(&self) -> Option<DecisionStatus> {
        match self {
            Self::Engine(err) => Some(err.decision_status()),
            Self::Message(_) => None,
        }
    }

    /// Borrow the underlying typed [`EngineError`], if present.
    #[cfg(test)]
    pub(crate) fn engine_error(&self) -> Option<&EngineError> {
        match self {
            Self::Engine(err) => Some(err),
            Self::Message(_) => None,
        }
    }
}

impl fmt::Display for FormError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(err) => err.fmt(f),
            Self::Message(msg) => f.write_str(msg),
        }
    }
}

impl From<EngineError> for FormError {
    fn from(err: EngineError) -> Self {
        Self::Engine(err)
    }
}

impl From<String> for FormError {
    fn from(msg: String) -> Self {
        Self::Message(msg)
    }
}

impl From<&str> for FormError {
    fn from(msg: &str) -> Self {
        Self::Message(msg.to_owned())
    }
}

impl PartialEq<&str> for FormError {
    fn eq(&self, other: &&str) -> bool {
        match self {
            Self::Message(msg) => msg == other,
            Self::Engine(err) => err.to_string() == *other,
        }
    }
}

impl PartialEq<String> for FormError {
    fn eq(&self, other: &String) -> bool {
        self == &other.as_str()
    }
}

pub(super) fn activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, (id, hit)) in d
        .class_play
        .combat
        .tactics
        .incoming_weapon_hits
        .iter()
        .enumerate()
    {
        if hit.target != "self"
            || hit.cancelled
            || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
        {
            continue;
        }
        FieldSpec::Check {
            label: format!(
                "Hit {id} actually interrupted this activation ({} damage)",
                hit.resolved_damage.unwrap_or(0)
            ),
            name: format!("{prefix}use_{index}"),
            checked: false,
            value: Some(id.clone()),
        }
        .render(out);
        FieldSpec::Number {
            label: "This injury's Concentration d20".into(),
            name: format!("{prefix}die_{index}"),
            value: String::new(),
        }
        .render(out);
    }
}

pub(super) fn activation_injuries(
    fields: &BTreeMap<String, String>,
    prefix: &str,
) -> Result<Vec<pcgen_core::spelltheft::SpellLikeActivationInjury>, String> {
    let mut result = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (key, id) in fields {
        let Some(index) = key.strip_prefix(&format!("{prefix}use_")) else {
            continue;
        };
        if index.is_empty() || !index.bytes().all(|byte| byte.is_ascii_digit()) || !seen.insert(id)
        {
            return Err("Invalid or duplicate activation injury selection".into());
        }
        result.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
            hit_id: id.clone(),
            die: number(fields, &format!("{prefix}die_{index}"))?,
        });
        if result.len() > 100 {
            return Err("At most 100 activation injuries may be selected".into());
        }
    }
    Ok(result)
}

pub(super) fn native_activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, event) in d.class_play.combat.native_damage_events.iter().enumerate() {
        if event.target != "self"
            || event.seconds != d.class_play.scene.encounter.seconds
            || event.damage <= 0
        {
            continue;
        }
        if event.source_hit.as_ref().is_some_and(|id| {
            d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(id)
                .is_some_and(|hit| {
                    hit.target == "self"
                        && !hit.cancelled
                        && hit.resolved_at == Some(event.seconds)
                        && hit.resolved_damage.is_some_and(|damage| damage > 0)
                })
        }) {
            continue;
        }
        let identity = format!("damage:{index}");
        FieldSpec::Check {
            label: format!(
                "Native injury {identity} actually interrupted this activation: {} damage, continuous {}. {}",
                event.damage, event.continuous, event.source
            ),
            name: format!("{prefix}use_{index}"),
            checked: false,
            value: Some(identity),
        }
        .render(out);
        FieldSpec::Number {
            label: "This native injury's Concentration d20".into(),
            name: format!("{prefix}die_{index}"),
            value: String::new(),
        }
        .render(out);
    }
}

pub(super) fn invocation_dispel_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (key, effect) in &d.class_play.draconic.draconic_adaptation_effects {
        if effect.expires <= d.class_play.scene.encounter.seconds || effect.sharing_rescinded {
            continue;
        }
        if let Some(cast) = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .filter(|cast| !cast.ended)
        {
            if effect.shared_from.is_some()
                && !cast
                    .resolved
                    .values()
                    .any(|outcome| outcome.effect == "full" && !outcome.resisted)
            {
                continue;
            }
            FieldSpec::Number {
                label: format!(
                    "Dispel {} adaptation on {} (CL {}) d20",
                    cast.spell, effect.target, cast.caster_level
                ),
                name: format!("{prefix}{key}"),
                value: String::new(),
            }
            .render(out);
        }
    }
    for (key, burn) in &d.class_play.combat.tactics.brimstone_burns {
        if burn.expires >= d.class_play.scene.encounter.seconds {
            if let Some(cast) = d.class_play.scene.cast_effects.get(key) {
                FieldSpec::Number {
                    label: format!(
                        "Dispel Brimstone source {key} on {} (CL {}) d20",
                        burn.target, cast.caster_level
                    ),
                    name: format!("{prefix}{key}"),
                    value: String::new(),
                }
                .render(out);
            }
        }
    }
    for name in [
        "Beguiling Influence",
        "Leaps and Bounds",
        "Dark One's Own Luck",
        "Devil's Sight",
        "See the Unseen",
        "Voidsense",
        "Fell Flight",
        "Spiderwalk",
        "Walk Unseen",
        "Entropic Warding",
    ] {
        if let Some(effect) = d
            .class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .get(name)
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
        {
            FieldSpec::Number {
                label: format!("Dispel {name} on self (CL {}) d20", effect.caster_level),
                name: format!("{prefix}warlock-invocation:{name}"),
                value: String::new(),
            }
            .render(out);
        }
    }
}

pub(super) fn value<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    f.get(key)
        .map(|s| s.trim())
        .ok_or_else(|| format!("Missing {key}"))
}

pub(super) fn number(f: &BTreeMap<String, String>, key: &str) -> Result<u32, String> {
    value(f, key)?
        .parse()
        .map_err(|_| format!("{key} requires a nonnegative integer"))
}
