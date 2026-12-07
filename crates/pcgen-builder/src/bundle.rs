//! Bundle validation, grouping, and fingerprint filtering helpers.

use crate::repository::{NativeSaveEnvelope, APPLICATION_VERSION, SAVE_SCHEMA};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Validation result for a character bundle before importing it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BundleReport {
    /// Characters whose schema is newer than this build supports.
    pub unsupported: Vec<String>,
    /// Characters written with a different rules fingerprint.
    pub fingerprint_mismatch: Vec<String>,
    /// Characters whose recorded application version differs.
    pub version_mismatch: Vec<String>,
}

impl BundleReport {
    /// Human-readable warnings; empty when the bundle looks fully compatible.
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if !self.unsupported.is_empty() {
            warnings.push(format!(
                "{} character(s) use an unsupported save schema: {}",
                self.unsupported.len(),
                self.unsupported.join(", ")
            ));
        }
        if !self.fingerprint_mismatch.is_empty() {
            warnings.push(format!(
                "{} character(s) were created with a different rules fingerprint: {}",
                self.fingerprint_mismatch.len(),
                self.fingerprint_mismatch.join(", ")
            ));
        }
        if !self.version_mismatch.is_empty() {
            warnings.push(format!(
                "{} character(s) were written by a different app version: {}",
                self.version_mismatch.len(),
                self.version_mismatch.join(", ")
            ));
        }
        warnings
    }

    pub fn is_compatible(&self) -> bool {
        self.unsupported.is_empty()
    }
}

/// Compare a bundle of characters against the current build's expectations.
pub fn validate_bundle(characters: &[NativeSaveEnvelope]) -> BundleReport {
    let mut report = BundleReport::default();
    for envelope in characters {
        let id = envelope.character.id.clone();
        if envelope.schema != SAVE_SCHEMA {
            report.unsupported.push(id.clone());
        }
        if envelope.application_version != APPLICATION_VERSION {
            report.version_mismatch.push(id.clone());
        }
    }
    report
}

/// Group a bundle's character ids by the rules fingerprint they were saved
/// with, so a caller can import only the group matching the active campaign.
pub fn group_by_fingerprint(characters: &[NativeSaveEnvelope]) -> BTreeMap<String, Vec<String>> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for envelope in characters {
        groups
            .entry(envelope.rules_fingerprint.clone())
            .or_default()
            .push(envelope.character.id.clone());
    }
    groups
}

/// Keep only the characters whose rules fingerprint matches `fingerprint`.
pub fn filter_by_fingerprint(
    characters: Vec<NativeSaveEnvelope>,
    fingerprint: &str,
) -> Vec<NativeSaveEnvelope> {
    characters
        .into_iter()
        .filter(|envelope| envelope.rules_fingerprint == fingerprint)
        .collect()
}

/// Compare a bundle against a specific rules fingerprint and report mismatches.
pub fn validate_bundle_fingerprint(
    characters: &[NativeSaveEnvelope],
    fingerprint: &str,
) -> BundleReport {
    let mut report = validate_bundle(characters);
    for envelope in characters {
        if envelope.rules_fingerprint != fingerprint {
            report
                .fingerprint_mismatch
                .push(envelope.character.id.clone());
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_engine_core::CharacterDraft;

    fn sample_envelope(id: &str, name: &str, fingerprint: &str) -> NativeSaveEnvelope {
        let draft = CharacterDraft {
            id: id.to_string(),
            name: name.to_string(),
            race_id: "Human".to_string(),
            ..CharacterDraft::default()
        };
        NativeSaveEnvelope::new(draft, fingerprint, None)
    }

    #[test]
    fn validate_bundle_flags_schema_and_fingerprint() {
        let ok = sample_envelope("ok", "Ok", "fp");
        let mut legacy = sample_envelope("old", "Old", "fp");
        legacy.schema = SAVE_SCHEMA - 1;
        let mut newer = sample_envelope("new", "New", "fp");
        newer.schema = SAVE_SCHEMA + 1;
        let mut other_fp = sample_envelope("fp", "FP", "other");
        other_fp.application_version = "0.0.0".to_string();

        let report = validate_bundle_fingerprint(&[ok, legacy, newer, other_fp], "fp");
        assert_eq!(
            report.unsupported,
            vec!["old".to_string(), "new".to_string()]
        );
        assert_eq!(report.fingerprint_mismatch, vec!["fp".to_string()]);
        assert_eq!(report.version_mismatch, vec!["fp".to_string()]);
        assert!(!report.is_compatible());
        assert_eq!(report.warnings().len(), 3);
    }

    #[test]
    fn group_by_fingerprint_buckets_characters() {
        let a = sample_envelope("a", "A", "fp-1");
        let b = sample_envelope("b", "B", "fp-1");
        let c = sample_envelope("c", "C", "fp-2");
        let groups = group_by_fingerprint(&[a.clone(), b.clone(), c.clone()]);
        assert_eq!(
            groups.get("fp-1").unwrap(),
            &vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(groups.get("fp-2").unwrap(), &vec!["c".to_string()]);

        let filtered = filter_by_fingerprint(vec![a, b, c], "fp-2");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].character.id, "c");
    }
}
