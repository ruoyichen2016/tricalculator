//! Declarative external extension pack metadata, save pins, and fail-closed diagnostics.
//!
//! `pcgen-core` never embeds concrete third-party or CRPG extension definitions;
//! it defines only the generic manifest, save-dependency pin, verification
//! diagnostics, and namespace predicate used by the loader and save upcaster.

use crate::coords::{ExtensionPackId, LensId};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Canonical namespace prefix segment identifying external extension symbols.
pub const EXTERNAL_SYMBOL_NAMESPACE: &str = "ext";

/// Declarative manifest loaded from an opt-in `extensions/<pack_id>/extension.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExtensionPackManifest {
    pub pack_id: ExtensionPackId,
    pub semver: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub lenses: Vec<LensId>,
    pub content_sha256: String,
}

impl ExtensionPackManifest {
    /// Build a minimal [`ExtensionPin`] suitable for persisting inside a character save envelope.
    pub fn to_pin(&self) -> ExtensionPin {
        ExtensionPin {
            pack_id: self.pack_id.clone(),
            semver: self.semver.clone(),
            content_sha256: self.content_sha256.clone(),
        }
    }
}

/// Minimal save-file dependency pin emitted *only* when a character references an external symbol.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExtensionPin {
    pub pack_id: ExtensionPackId,
    pub semver: String,
    pub content_sha256: String,
}

impl ExtensionPin {
    /// Verify this pin against an optionally mounted [`ExtensionPackManifest`].
    pub fn verify_against(
        &self,
        mounted: Option<&ExtensionPackManifest>,
    ) -> Option<ExtensionDiagnostic> {
        match mounted {
            None => Some(ExtensionDiagnostic::MissingExtension {
                pack_id: self.pack_id.clone(),
                semver: self.semver.clone(),
            }),
            Some(manifest) if manifest.content_sha256 != self.content_sha256 => {
                Some(ExtensionDiagnostic::ExtensionHashChanged {
                    pack_id: self.pack_id.clone(),
                    expected_sha256: self.content_sha256.clone(),
                    actual_sha256: manifest.content_sha256.clone(),
                })
            }
            Some(_) => None,
        }
    }
}

/// Fail-closed quarantine diagnostic emitted when a save's pinned extension is
/// missing or its content digest has drifted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExtensionDiagnostic {
    MissingExtension {
        pack_id: ExtensionPackId,
        semver: String,
    },
    ExtensionHashChanged {
        pack_id: ExtensionPackId,
        expected_sha256: String,
        actual_sha256: String,
    },
}

impl fmt::Display for ExtensionDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingExtension { pack_id, semver } => {
                write!(f, "missing required extension '{pack_id}' (semver {semver})")
            }
            Self::ExtensionHashChanged {
                pack_id,
                expected_sha256,
                actual_sha256,
            } => write!(
                f,
                "extension '{pack_id}' digest mismatch: expected {expected_sha256}, found {actual_sha256}"
            ),
        }
    }
}

/// Returns `true` if `sym` carries the external extension symbol namespace prefix (`<ns>:`).
pub fn is_external_symbol(sym: &str) -> bool {
    let mut parts = sym.splitn(2, ':');
    matches!(
        (parts.next(), parts.next()),
        (Some(EXTERNAL_SYMBOL_NAMESPACE), Some(_))
    )
}

/// Parse an external symbol `<ns>:<pack_id>:<local_id>` into `(ExtensionPackId, local_id)`.
pub fn parse_external_symbol(sym: &str) -> Option<(ExtensionPackId, &str)> {
    let mut parts = sym.splitn(3, ':');
    let ns = parts.next()?;
    let pack = parts.next()?;
    let local = parts.next()?;
    if ns != EXTERNAL_SYMBOL_NAMESPACE || pack.is_empty() || local.is_empty() {
        return None;
    }
    Some((ExtensionPackId::new(pack), local))
}

/// Verify all save-pinned extensions against the currently mounted manifests.
pub fn verify_extension_pins(
    pins: &[ExtensionPin],
    mounted: &[ExtensionPackManifest],
) -> Vec<ExtensionDiagnostic> {
    pins.iter()
        .filter_map(|pin| {
            let found = mounted.iter().find(|m| m.pack_id == pin.pack_id);
            pin.verify_against(found)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_external(pack: &str, local: &str) -> String {
        format!("{EXTERNAL_SYMBOL_NAMESPACE}:{pack}:{local}")
    }

    #[test]
    fn detects_and_parses_external_symbols_cleanly() {
        let external = synthetic_external("sample_pack", "custom_cut");
        assert!(is_external_symbol(&external));
        assert!(is_external_symbol(&format!("{EXTERNAL_SYMBOL_NAMESPACE}:")));
        assert!(!is_external_symbol(EXTERNAL_SYMBOL_NAMESPACE));
        assert!(!is_external_symbol("dnd35"));
        assert!(!is_external_symbol("pf1_core"));
        assert!(!is_external_symbol("external:pack:item"));

        let parsed = parse_external_symbol(&external);
        assert_eq!(
            parsed,
            Some((ExtensionPackId::new("sample_pack"), "custom_cut"))
        );
        assert_eq!(
            parse_external_symbol(&format!("{EXTERNAL_SYMBOL_NAMESPACE}::local")),
            None
        );
        assert_eq!(
            parse_external_symbol(&format!("{EXTERNAL_SYMBOL_NAMESPACE}:pack:")),
            None
        );
    }

    #[test]
    fn verifies_extension_pins_and_reports_quarantine_diagnostics() {
        let manifest = ExtensionPackManifest {
            pack_id: ExtensionPackId::new("sample_pack"),
            semver: "0.1.0".to_string(),
            description: "Synthetic test extension".to_string(),
            lenses: vec![LensId::new(synthetic_external("sample_pack", "cut"))],
            content_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_string(),
        };
        let valid_pin = manifest.to_pin();
        assert!(verify_extension_pins(
            std::slice::from_ref(&valid_pin),
            std::slice::from_ref(&manifest)
        )
        .is_empty());

        // Missing extension diagnostic
        let missing = verify_extension_pins(std::slice::from_ref(&valid_pin), &[]);
        assert_eq!(
            missing,
            vec![ExtensionDiagnostic::MissingExtension {
                pack_id: ExtensionPackId::new("sample_pack"),
                semver: "0.1.0".to_string(),
            }]
        );

        // Hash drift diagnostic
        let mut drifted = manifest;
        drifted.content_sha256 =
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string();
        let drift_diag = verify_extension_pins(&[valid_pin], &[drifted]);
        assert_eq!(
            drift_diag,
            vec![ExtensionDiagnostic::ExtensionHashChanged {
                pack_id: ExtensionPackId::new("sample_pack"),
                expected_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                    .to_string(),
                actual_sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                    .to_string(),
            }]
        );
    }
}
