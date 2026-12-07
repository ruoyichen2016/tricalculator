//! Strongly-typed operation dispatch and shared form-parsing helpers for tracking forms.
use crate::forms::{value, FormError, FormResult};
use pcgen_core::tracking::HideContext;
use std::collections::BTreeMap;

/// Exhaustive set of encounter/tracking form operations dispatched by `tracking_forms::execute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TrackingOp {
    AgeTransition,
    HideOpposed,
    HideEligibility,
    ScoutFlawlessStride,
    WoodlandStrideMove,
    Undergrowth,
    TrailPresence,
    Tracking,
}

impl TrackingOp {
    /// Parses a raw `op` string into its typed `TrackingOp` variant.
    pub(super) fn parse(raw: &str) -> FormResult<Self> {
        serde_json::from_value(serde_json::Value::String(raw.to_owned()))
            .map_err(|_| FormError::invalid_field("Unknown operation"))
    }

    /// Extracts and parses the `op` form field from a submitted form map.
    pub(super) fn from_form(f: &BTreeMap<String, String>) -> FormResult<Self> {
        Self::parse(value(f, "op")?)
    }
}

/// Deserializes a single-value form field (such as a `<select>` option) via serde.
pub(super) fn choice<T: serde::de::DeserializeOwned>(
    f: &BTreeMap<String, String>,
    key: &str,
) -> FormResult<T> {
    serde_json::from_value(serde_json::Value::String(value(f, key)?.into()))
        .map_err(|_| FormError::invalid_field(format!("Invalid {key}")))
}

/// Returns a field's raw string slice if present and non-empty after trimming whitespace.
pub(super) fn non_empty_field<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    f.get(key)
        .filter(|value| !value.trim().is_empty())
        .map(String::as_str)
}

/// Builds a `HideContext` from checkbox form flags.
pub(super) fn hide_context(f: &BTreeMap<String, String>) -> HideContext {
    HideContext {
        natural_terrain: f.contains_key("natural"),
        cover_or_concealment: f.contains_key("cover"),
        observed: f.contains_key("observed"),
        diversion: f.contains_key("diversion"),
        hiding_place_reachable: f.contains_key("reachable"),
    }
}

/// Parses newline-delimited terrain impairments from the Flawless Stride textarea.
pub(super) fn parse_impairments(f: &BTreeMap<String, String>) -> Vec<String> {
    f.get("impairments")
        .map(|value| {
            value
                .lines()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Parses JSON grid coordinates for a Woodland Stride route.
pub(super) fn parse_woodland_steps(f: &BTreeMap<String, String>) -> FormResult<Vec<[i32; 2]>> {
    serde_json::from_str(value(f, "woodland_steps")?).map_err(|error| {
        FormError::invalid_field(format!("Invalid Woodland Stride route: {error}"))
    })
}
