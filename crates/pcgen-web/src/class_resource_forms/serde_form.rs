//! Typed serde form deserialization and shared HTML form helpers for class resources.
//!
//! HTML `<form method="post">` submissions arrive as `BTreeMap<String, String>` where:
//! - every value is a decimal/text string (possibly empty `""` for optional inputs),
//! - checked checkboxes appear as present keys (any string value) while unchecked checkboxes
//!   are absent keys, and
//! - hidden envelope fields (`id`, `revision`, `op`, `view`) are always present alongside
//!   operation-specific fields.
//!
//! `deserialize_form` feeds trimmed string values directly into a `serde` `MapDeserializer`
//! without intermediate `serde_json::Value` allocations.

use super::super::forms::{number, value};
use super::super::ui::escape;
use pcgen_core::magic::TapestryTargets;
use pcgen_engine::CharacterDraft;
use serde::de::{self, Deserialize, DeserializeOwned, IntoDeserializer};
use serde::Deserializer;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::str::FromStr;

/// Deserialize a strongly-typed request struct or serde-tagged enum directly from an HTML
/// form field map, trimming outer whitespace on values to match `forms::value`.
pub(super) fn deserialize_form<T: DeserializeOwned>(
    f: &BTreeMap<String, String>,
) -> Result<T, String> {
    let de = de::value::MapDeserializer::<_, de::value::Error>::new(
        f.iter().map(|(k, v)| (k.as_str(), v.trim())),
    );
    T::deserialize(de).map_err(|err| err.to_string())
}

/// Deserialize a serde-tagged unit op enum from a single trimmed `"op"` string without
/// buffering the rest of the form payload.
pub(super) fn deserialize_op_tag<T: DeserializeOwned>(op: &str) -> Result<T, String> {
    let de = de::value::MapDeserializer::<_, de::value::Error>::new(std::iter::once(("op", op)));
    T::deserialize(de).map_err(|err| err.to_string())
}

/// Serde field deserializer for HTML checkboxes: any present key yields `true`
/// (pair with `#[serde(default, deserialize_with = "checkbox")]` so absent keys yield `false`).
pub(super) fn checkbox<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let _ = de::IgnoredAny::deserialize(d)?;
    Ok(true)
}

/// Serde field deserializer for required `FromStr` scalar fields (e.g. `u32`, `i32`, `usize`).
pub(super) fn from_str<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
{
    let raw = String::deserialize(d)?;
    let trimmed = raw.trim();
    trimmed
        .parse::<T>()
        .map_err(|_| de::Error::custom(format!("Invalid numeric value `{trimmed}`")))
}

/// Serde field deserializer for optional `FromStr` fields where an empty/blank string
/// means `None` (pair with `#[serde(default, ...)]` when the key itself may be omitted).
pub(super) fn opt_from_str<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
{
    let raw = String::deserialize(d)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        trimmed
            .parse::<T>()
            .map(Some)
            .map_err(|_| de::Error::custom(format!("Invalid numeric value `{trimmed}`")))
    }
}

/// Serde field deserializer for optional text fields where empty/whitespace-only means `None`.
pub(super) fn opt_nonempty<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let raw = String::deserialize(d)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}

/// Serde field deserializer for optional serde-string enum fields where blank means `None`.
pub(super) fn opt_serde_str<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let raw = String::deserialize(d)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        T::deserialize(trimmed.into_deserializer())
            .map(Some)
            .map_err(|err: de::value::Error| de::Error::custom(err.to_string()))
    }
}

/// Serde field deserializer for optional JSON-encoded form fields (empty means `T::default()`).
pub(super) fn opt_json<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let raw = String::deserialize(d)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(T::default())
    } else {
        serde_json::from_str(trimmed)
            .map_err(|err| de::Error::custom(format!("Invalid JSON value: {err}")))
    }
}

/// Serde field deserializer splitting a textarea into trimmed non-empty lines.
pub(super) fn non_empty_lines<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let raw = String::deserialize(d)?;
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Parse a required scalar form value via `FromStr`.
pub(super) fn scalar<T: FromStr>(f: &BTreeMap<String, String>, key: &str) -> Result<T, String> {
    value(f, key)?.parse().map_err(|_| format!("Invalid {key}"))
}

/// Parse a required serde-string enum field without allocating a `serde_json::Value`.
pub(super) fn parse_enum<T: DeserializeOwned>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> Result<T, String> {
    T::deserialize(value(f, key)?.into_deserializer()).map_err(|_: de::value::Error| err.into())
}

/// Parse an optional serde-string enum field (absent or blank -> `Ok(None)`).
pub(super) fn opt_parse_enum<T: DeserializeOwned>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> Result<Option<T>, String> {
    f.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| T::deserialize(s.into_deserializer()).map_err(|_: de::value::Error| err.into()))
        .transpose()
}

/// Parse an optional scalar field (absent or blank -> `Ok(None)`).
pub(super) fn opt_scalar<T: FromStr>(
    f: &BTreeMap<String, String>,
    key: &str,
    err: &str,
) -> Result<Option<T>, String> {
    f.get(key)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().map_err(|_| err.into()))
        .transpose()
}

/// Read an optional trimmed non-empty string field.
pub(super) fn opt_str<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    f.get(key).map(|s| s.trim()).filter(|s| !s.is_empty())
}

pub(super) fn spelleater_consumption(
    f: &BTreeMap<String, String>,
) -> Result<Option<pcgen_core::spelltheft::SpelleaterConsumption>, String> {
    use pcgen_core::spelltheft::SpelleaterConsumption;
    Ok(
        match f.get("consume_mode").map(String::as_str).unwrap_or("store") {
            "store" => None,
            "healing" => Some(SpelleaterConsumption::Healing),
            "neutralize_poison" => Some(SpelleaterConsumption::NeutralizePoison),
            "remove_disease" => Some(SpelleaterConsumption::RemoveDisease),
            "restoration" => Some(SpelleaterConsumption::Restoration {
                drained_ability: opt_str(f, "consume_drained_ability").map(str::to_owned),
                other_components_resolved: f.contains_key("consume_other_components_resolved"),
            }),
            _ => return Err("Invalid stolen-energy disposition".into()),
        },
    )
}

pub(super) fn magic_aura_facts(
    f: &BTreeMap<String, String>,
) -> Result<Vec<pcgen_core::tactics::DetectMagicAura>, String> {
    let mut auras = vec![];
    for index in 0..8 {
        let key = |suffix: &str| format!("a{index}_{suffix}");
        let id = f.get(&key("id")).map(String::as_str).unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let optional = |suffix: &str| -> Result<Option<u32>, String> {
            opt_scalar(f, &key(suffix), &format!("Invalid aura {suffix}"))
        };
        auras.push(pcgen_core::tactics::DetectMagicAura {
            id: id.into(),
            source: value(f, &key("source"))?.into(),
            school: value(f, &key("school"))?.into(),
            spell_level: optional("spell_level")?,
            item_caster_level: optional("item_level")?,
            distance_feet: number(f, &key("distance"))?,
            within_cone: f.contains_key(&key("cone")),
            stone_inches: number(f, &key("stone"))?,
            metal_inches: number(f, &key("metal"))?,
            lead_sheet: f.contains_key(&key("lead")),
            wood_or_dirt_inches: number(f, &key("wood"))?,
            in_line_of_sight: f.contains_key(&key("sight")),
            spellcraft_die: optional("die")?,
        });
    }
    Ok(auras)
}

pub(super) fn select(out: &mut String, label: &str, name: &str, options: &[(&str, &str)]) {
    let _ = write!(out, "<label>{label}<select name=\"{name}\">");
    for (value, text) in options {
        let _ = write!(
            out,
            "<option value=\"{}\">{}</option>",
            escape(value),
            escape(text)
        );
    }
    out.push_str("</select></label>");
}

pub(super) fn targets(
    out: &mut String,
    prefix: &str,
    d: &CharacterDraft,
    selected: &[String],
    choice: Option<&str>,
) {
    out.push_str("<fieldset><legend>Recipients</legend>");
    for (i, (id, _)) in d.class_play.scene.actors.iter().enumerate() {
        if prefix == "members_" && id == "self" {
            continue;
        }
        if prefix != "members_"
            && id != "self"
            && !d
                .class_play
                .scene
                .resources
                .tapestry
                .as_ref()
                .is_some_and(|t| t.members.contains(id))
        {
            continue;
        }
        let _ = write!(
            out,
            "<label class=\"check\"><input type=\"checkbox\" name=\"{prefix}target_{i}\" value=\"{}\" {}>{}</label>",
            escape(id),
            if selected.contains(id) { "checked" } else { "" },
            escape(id)
        );
    }
    out.push_str("</fieldset>");
    if prefix != "members_" {
        let _ = write!(
            out,
            "<label>Shared spell choice<select name=\"{prefix}choice\">"
        );
        for option in [
            "",
            "warm",
            "chill",
            "acid",
            "cold",
            "electricity",
            "fire",
            "sonic",
        ] {
            let _ = write!(
                out,
                "<option value=\"{option}\" {}>{}</option>",
                if choice == Some(option) {
                    "selected"
                } else {
                    ""
                },
                if option.is_empty() {
                    "None / not applicable"
                } else {
                    option
                }
            );
        }
        out.push_str("</select></label>");
    }
}

pub(super) fn parse_targets(
    f: &BTreeMap<String, String>,
    prefix: &str,
) -> Result<TapestryTargets, String> {
    let mut recipients = vec![];
    for (k, v) in f {
        if k.starts_with(&format!("{prefix}target_")) && !v.trim().is_empty() {
            recipients.push(v.trim().to_string());
        }
    }
    let choice = f
        .get(&format!("{prefix}choice"))
        .filter(|s| !s.is_empty())
        .cloned();
    Ok(TapestryTargets { recipients, choice })
}

pub(super) fn roll(f: &BTreeMap<String, String>) -> Result<Option<u32>, String> {
    let s = value(f, "roll")?;
    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(number(f, "roll")?))
    }
}
