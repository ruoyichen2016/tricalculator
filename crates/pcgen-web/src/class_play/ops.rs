//! Strongly-typed serde operation dispatch and form-field parsing helpers for `/class-play`.
//!
//! Each domain submodule owns a `#[serde(tag = "op", rename_all = "snake_case")]` unit enum
//! representing its HTML form operations; `ClassPlayOp` composes them so every operation owned
//! by `class_play` is validated and dispatched through `serde` with zero raw string op matching.

use super::air_control::AirControlOp;
use super::arcane_draconic::ArcaneDraconicOp;
use super::companions_martial::CompanionsMartialOp;
use super::hexblade_spellbook::HexbladeSpellbookOp;
use super::psionics_writing::PsionicsWritingOp;
use crate::forms::{value, FormError, FormResult};
use crate::non_vancian_forms::NonVancianOp;
use serde::de::{self, DeserializeOwned, IntoDeserializer};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::str::FromStr;

/// Unified typed operation tag owned directly by `/class-play`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub(super) enum ClassPlayOp {
    PsionicsWriting(PsionicsWritingOp),
    CompanionsMartial(CompanionsMartialOp),
    ArcaneDraconic(ArcaneDraconicOp),
    HexbladeSpellbook(HexbladeSpellbookOp),
    AirControl(AirControlOp),
    NonVancian(NonVancianOp),
}

/// Dispatch decision for a submitted `/class-play` form's `"op"` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClassPlayRoute {
    /// Operation owned directly by a typed `class_play` sub-domain handler.
    Direct(ClassPlayOp),
    /// Operation not owned directly by `class_play`; delegated to `class_resource_forms::execute`,
    /// which validates against `ClassResourceOp` and rejects unknown ops with `"Unknown operation"`.
    ClassResourceDelegate,
}

/// Deserialize a serde-tagged unit op enum from a single trimmed `"op"` string without
/// allocating an intermediate `serde_json::Value`.
pub(super) fn deserialize_op_tag<T: DeserializeOwned>(op: &str) -> FormResult<T> {
    let de = de::value::MapDeserializer::<_, de::value::Error>::new(std::iter::once(("op", op)));
    T::deserialize(de).map_err(|err| FormError::invalid_field(err.to_string()))
}

/// Parse the `"op"` form field into a strongly-typed `ClassPlayOp`.
///
/// - absent `"op"` key -> `Err(FormError::InvalidField("Missing op"))`
/// - unknown, empty, or delegated `"op"` value -> `Err(FormError::InvalidField("Unknown operation"))`
#[cfg(test)]
pub(super) fn parse_op(f: &BTreeMap<String, String>) -> FormResult<ClassPlayOp> {
    let op = value(f, "op")?;
    deserialize_op_tag::<ClassPlayOp>(op).map_err(|_| FormError::invalid_field("Unknown operation"))
}

/// Resolve the `"op"` form field into either a direct `ClassPlayOp` or delegation to
/// `class_resource_forms::execute`, preserving `FormError::InvalidField("Missing op")` when `"op"` is absent.
pub(super) fn route_op(f: &BTreeMap<String, String>) -> FormResult<ClassPlayRoute> {
    let op = value(f, "op")?;
    match deserialize_op_tag::<ClassPlayOp>(op) {
        Ok(parsed) => Ok(ClassPlayRoute::Direct(parsed)),
        Err(_) => Ok(ClassPlayRoute::ClassResourceDelegate),
    }
}

/// Parse a required serde-string enum field with a domain-specific error message.
pub(super) fn parse_enum<T: DeserializeOwned>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> FormResult<T> {
    T::deserialize(value(f, key)?.into_deserializer())
        .map_err(|_: de::value::Error| FormError::invalid_field(err))
}

/// Parse a required scalar form value with a domain-specific error message.
pub(super) fn parse_required_scalar<T: FromStr>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> FormResult<T> {
    value(f, key)?
        .parse()
        .map_err(|_| FormError::invalid_field(err))
}

/// Parse an optional scalar field (absent or whitespace-only -> `Ok(None)`).
pub(super) fn opt_scalar<T: FromStr>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> FormResult<Option<T>> {
    f.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().map_err(|_| FormError::invalid_field(err)))
        .transpose()
}

/// Read an optional trimmed non-empty string field.
pub(super) fn opt_str<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    f.get(key).map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// Read an optional string field as-is when its trimmed content is non-empty.
pub(super) fn opt_raw_nonempty<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    f.get(key)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
}

/// Parse a required semicolon-delimited list into trimmed non-empty strings.
pub(super) fn semicolon_list(f: &BTreeMap<String, String>, key: &str) -> FormResult<Vec<String>> {
    Ok(value(f, key)?
        .split(';')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}
