//! Current-schema (`SAVE_SCHEMA = 3`) native save parsing, minimal `ExtensionPin`
//! computation, and fail-closed missing-extension quarantine.
//!
//! Legacy save conversion and retired-field inheritance are strictly externalized
//! to the `pcgen-save-migrate` crate so `pcgen-builder` remains 100% pure
//! current-schema storage and validation logic.

use crate::error::BuilderError;
use crate::repository::{NativeSaveEnvelope, SAVE_SCHEMA};
use pcgen_core::coords::ExtensionPackId;
use pcgen_core::extensions::{
    parse_external_symbol, verify_extension_pins, ExtensionDiagnostic, ExtensionPackManifest,
    ExtensionPin,
};
use pcgen_engine_core::{CharacterDraft, CharacterSnapshot, SnapshotDomain};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Fatal-to-dependent-domains diagnostic emitted when a loaded character save
/// references an external extension pack that is not currently mounted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Diagnostic {
    MissingExtension {
        pack_id: ExtensionPackId,
        semver: String,
        referenced_symbols: Vec<String>,
        dependent_domains: Vec<SnapshotDomain>,
    },
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingExtension {
                pack_id,
                semver,
                referenced_symbols,
                ..
            } => write!(
                f,
                "missing required extension '{pack_id}' (semver {semver}) for symbols [{}]",
                referenced_symbols.join(", ")
            ),
        }
    }
}

/// Non-fatal audit notice recorded during save load or external migration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuditNotice {
    UpcastedSchema {
        from: u32,
        to: u32,
    },
    ExtensionHashChanged {
        pack_id: ExtensionPackId,
        expected_sha256: String,
        actual_sha256: String,
    },
}

impl fmt::Display for AuditNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UpcastedSchema { from, to } => {
                write!(f, "upcasted native save schema {from} -> {to}")
            }
            Self::ExtensionHashChanged {
                pack_id,
                expected_sha256,
                actual_sha256,
            } => write!(
                f,
                "extension '{pack_id}' content digest drifted (expected {expected_sha256}, active {actual_sha256})"
            ),
        }
    }
}

/// Fail-closed quarantine status of a [`SnapshotDomain`] after extension verification.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DomainQuarantineStatus {
    Active,
    Suppressed { reasons: Vec<String> },
}

impl DomainQuarantineStatus {
    pub const fn is_suppressed(&self) -> bool {
        matches!(self, Self::Suppressed { .. })
    }
}

/// Lossless load result pairing the parsed [`NativeSaveEnvelope`] with any
/// fail-closed quarantine diagnostics, non-fatal audit notices, and per-domain
/// suppression states.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveLoadOutcome {
    pub envelope: NativeSaveEnvelope,
    pub migrated_from_schema: Option<u32>,
    pub diagnostics: Vec<Diagnostic>,
    pub audit_notices: Vec<AuditNotice>,
    pub domain_status: BTreeMap<SnapshotDomain, DomainQuarantineStatus>,
}

impl SaveLoadOutcome {
    /// True if at least one required extension is missing and dependent domains are suppressed.
    pub fn is_quarantined(&self) -> bool {
        !self.diagnostics.is_empty()
    }

    /// True if `domain` is marked [`DomainQuarantineStatus::Suppressed`].
    pub fn is_domain_suppressed(&self, domain: SnapshotDomain) -> bool {
        self.domain_status
            .get(&domain)
            .is_some_and(DomainQuarantineStatus::is_suppressed)
    }

    /// Return all [`SnapshotDomain`]s currently quarantined as `Suppressed`.
    pub fn suppressed_domains(&self) -> Vec<SnapshotDomain> {
        self.domain_status
            .iter()
            .filter_map(|(&domain, status)| status.is_suppressed().then_some(domain))
            .collect()
    }

    /// Apply fail-closed domain suppression onto an evaluated [`CharacterSnapshot`],
    /// recording every missing-extension reason onto its dependent domains without
    /// altering or stripping the underlying character draft.
    pub fn apply_quarantine_to_snapshot(&self, snapshot: &mut CharacterSnapshot) {
        for (&domain, status) in &self.domain_status {
            if let DomainQuarantineStatus::Suppressed { reasons } = status {
                for reason in reasons {
                    snapshot.record_diagnostic(domain, reason.clone());
                }
            }
        }
    }
}

/// Collect every external extension symbol referenced anywhere on `draft`.
pub fn collect_referenced_external_symbols(draft: &CharacterDraft) -> BTreeSet<String> {
    draft.referenced_external_symbols()
}

/// Compute the minimal sorted list of [`ExtensionPin`]s strictly covering the
/// external extension packs actually referenced by `draft`.
///
/// Pure tabletop characters (zero referenced external symbols) ALWAYS yield an
/// empty `Vec`, even when optional extension packs are mounted.
pub fn compute_minimal_extension_pins(
    draft: &CharacterDraft,
    mounted: &[ExtensionPackManifest],
) -> Vec<ExtensionPin> {
    let referenced = collect_referenced_external_symbols(draft);
    if referenced.is_empty() {
        return Vec::new();
    }

    let mut needed_pack_ids = BTreeSet::new();
    for sym in &referenced {
        if let Some((pack_id, _)) = parse_external_symbol(sym) {
            needed_pack_ids.insert(pack_id);
        }
    }

    let mut pins = Vec::new();
    for pack_id in needed_pack_ids {
        if let Some(manifest) = mounted.iter().find(|m| m.pack_id == pack_id) {
            pins.push(manifest.to_pin());
        } else if let Some(existing) = draft
            .required_extensions
            .iter()
            .find(|pin| pin.pack_id == pack_id)
        {
            pins.push(existing.clone());
        } else {
            pins.push(ExtensionPin {
                pack_id,
                semver: "0.0.0".to_string(),
                content_sha256: String::new(),
            });
        }
    }
    pins.sort();
    pins.dedup();
    pins
}

/// Synchronize `required_extensions` between the outer save envelope and the
/// inner character draft when only one side carries pins.
pub fn synchronize_envelope_extension_pins(envelope: &mut NativeSaveEnvelope) {
    if envelope.required_extensions.is_empty() && !envelope.character.required_extensions.is_empty()
    {
        envelope.required_extensions = envelope.character.required_extensions.clone();
    } else if envelope.character.required_extensions.is_empty()
        && !envelope.required_extensions.is_empty()
    {
        envelope.character.required_extensions = envelope.required_extensions.clone();
    }
}

/// Strictly parse a current-schema (`SAVE_SCHEMA`) native save JSON payload.
///
/// Rejects older schemas (`1 <= schema < SAVE_SCHEMA`) with
/// [`BuilderError::LegacySchemaRequiresMigration`] so callers route legacy saves
/// through the external `pcgen-save-migrate` crate, and rejects missing/zero or
/// future schemas (`schema > SAVE_SCHEMA`) with [`BuilderError::UnsupportedSchema`].
pub fn parse_current_envelope_bytes(bytes: &[u8]) -> Result<NativeSaveEnvelope, BuilderError> {
    let raw: Value = serde_json::from_slice(bytes)?;
    let schema = raw
        .get("schema")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or(BuilderError::UnsupportedSchema {
            found: 0,
            max: SAVE_SCHEMA,
        })?;

    if schema == 0 || schema > SAVE_SCHEMA {
        return Err(BuilderError::UnsupportedSchema {
            found: schema,
            max: SAVE_SCHEMA,
        });
    }
    if schema < SAVE_SCHEMA {
        return Err(BuilderError::LegacySchemaRequiresMigration {
            found: schema,
            expected: SAVE_SCHEMA,
        });
    }

    let mut envelope: NativeSaveEnvelope = serde_json::from_value(raw)?;
    synchronize_envelope_extension_pins(&mut envelope);
    envelope
        .character
        .refresh_build_projection()
        .map_err(|e| BuilderError::DerivedUnavailable(e.to_string()))?;
    Ok(envelope)
}

/// Evaluate fail-closed extension quarantine on an already-parsed envelope
/// against the currently `mounted` extension manifests.
pub fn evaluate_extension_quarantine(
    envelope: &NativeSaveEnvelope,
    mounted: &[ExtensionPackManifest],
) -> (
    Vec<Diagnostic>,
    Vec<AuditNotice>,
    BTreeMap<SnapshotDomain, DomainQuarantineStatus>,
) {
    let mut pins_by_pack: BTreeMap<ExtensionPackId, ExtensionPin> = BTreeMap::new();
    for pin in envelope
        .required_extensions
        .iter()
        .chain(envelope.character.required_extensions.iter())
    {
        pins_by_pack
            .entry(pin.pack_id.clone())
            .or_insert_with(|| pin.clone());
    }

    let referenced_by_pack = group_referenced_symbols_by_pack(&envelope.character);
    for pack_id in referenced_by_pack.keys() {
        pins_by_pack
            .entry(pack_id.clone())
            .or_insert_with(|| ExtensionPin {
                pack_id: pack_id.clone(),
                semver: "0.0.0".to_string(),
                content_sha256: String::new(),
            });
    }

    let all_pins: Vec<ExtensionPin> = pins_by_pack.into_values().collect();
    let raw_diags = verify_extension_pins(&all_pins, mounted);

    let mut diagnostics = Vec::new();
    let mut audit_notices = Vec::new();
    let mut suppression_reasons: BTreeMap<SnapshotDomain, Vec<String>> = BTreeMap::new();

    for diag in raw_diags {
        match diag {
            ExtensionDiagnostic::MissingExtension { pack_id, semver } => {
                let referenced_symbols: Vec<String> = referenced_by_pack
                    .get(&pack_id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect();
                let dependent_domains = dependent_domains_for_pack(&envelope.character, &pack_id);
                let missing = Diagnostic::MissingExtension {
                    pack_id,
                    semver,
                    referenced_symbols,
                    dependent_domains: dependent_domains.clone(),
                };
                let reason_text = missing.to_string();
                for domain in dependent_domains {
                    let bucket = suppression_reasons.entry(domain).or_default();
                    if !bucket.contains(&reason_text) {
                        bucket.push(reason_text.clone());
                    }
                }
                diagnostics.push(missing);
            }
            ExtensionDiagnostic::ExtensionHashChanged {
                pack_id,
                expected_sha256,
                actual_sha256,
            } => {
                // Skip hash-drift notice for synthesized unpinned symbol references
                // (empty expected_sha256); only real pinned hashes trigger drift audits.
                if !expected_sha256.is_empty() {
                    // Non-fatal drift notice: does NOT fail load and does NOT suppress domains.
                    audit_notices.push(AuditNotice::ExtensionHashChanged {
                        pack_id,
                        expected_sha256,
                        actual_sha256,
                    });
                }
            }
        }
    }

    let mut domain_status = BTreeMap::new();
    for &domain in SnapshotDomain::ALL {
        let status = match suppression_reasons.remove(&domain) {
            Some(reasons) if !reasons.is_empty() => DomainQuarantineStatus::Suppressed { reasons },
            _ => DomainQuarantineStatus::Active,
        };
        domain_status.insert(domain, status);
    }

    (diagnostics, audit_notices, domain_status)
}

fn group_referenced_symbols_by_pack(
    draft: &CharacterDraft,
) -> BTreeMap<ExtensionPackId, BTreeSet<String>> {
    let mut by_pack: BTreeMap<ExtensionPackId, BTreeSet<String>> = BTreeMap::new();
    for sym in collect_referenced_external_symbols(draft) {
        if let Some((pack_id, _)) = parse_external_symbol(&sym) {
            by_pack.entry(pack_id).or_default().insert(sym);
        }
    }
    by_pack
}

fn symbol_belongs_to_pack(sym: &str, pack_id: &ExtensionPackId) -> bool {
    parse_external_symbol(sym).is_some_and(|(found, _)| found == *pack_id)
}

fn dependent_domains_for_pack(
    draft: &CharacterDraft,
    pack_id: &ExtensionPackId,
) -> Vec<SnapshotDomain> {
    let mut domains = BTreeSet::new();

    if draft
        .active_lens_id
        .as_ref()
        .is_some_and(|id| symbol_belongs_to_pack(id.as_str(), pack_id))
        || draft
            .horizon_lens
            .as_ref()
            .is_some_and(|h| symbol_belongs_to_pack(h.skill_cut.cut_id.as_str(), pack_id))
    {
        domains.insert(SnapshotDomain::Skills);
        domains.insert(SnapshotDomain::General);
    }

    for decision in &draft.decisions {
        let touches = symbol_belongs_to_pack(decision.slot_path.as_str(), pack_id)
            || decision
                .binding
                .values()
                .iter()
                .any(|v| symbol_belongs_to_pack(v, pack_id))
            || decision
                .distinct_from
                .iter()
                .any(|peer| symbol_belongs_to_pack(peer.as_str(), pack_id));
        if touches {
            domains.insert(SnapshotDomain::General);
            domains.insert(SnapshotDomain::Skills);
        }
    }

    for fcb in &draft.fcb_choices {
        let target_touches = fcb.target.as_ref().is_some_and(|target| match target {
            pcgen_core::decisions::FcbChoiceTarget::Channel(ch) => {
                symbol_belongs_to_pack(ch.as_str(), pack_id)
            }
            pcgen_core::decisions::FcbChoiceTarget::DecisionBudget(path) => {
                symbol_belongs_to_pack(path.as_str(), pack_id)
            }
        });
        let touches = symbol_belongs_to_pack(fcb.class_family.as_str(), pack_id)
            || symbol_belongs_to_pack(fcb.option_id.as_str(), pack_id)
            || target_touches;
        if touches {
            domains.insert(SnapshotDomain::General);
        }
    }

    if draft
        .subordinates
        .iter()
        .any(|sub| subordinate_belongs_to_pack(sub, pack_id))
    {
        domains.insert(SnapshotDomain::Companions);
    }

    if domains.is_empty() {
        domains.insert(SnapshotDomain::Skills);
        domains.insert(SnapshotDomain::General);
    }

    domains.into_iter().collect()
}

fn subordinate_belongs_to_pack(
    sub: &pcgen_core::subordinates::SubordinateEntity,
    pack_id: &ExtensionPackId,
) -> bool {
    if sub
        .scaling_track
        .as_ref()
        .is_some_and(|track| symbol_belongs_to_pack(track.as_str(), pack_id))
    {
        return true;
    }
    if sub.master_grants.iter().any(|grant| {
        grant
            .channel_modifiers
            .iter()
            .any(|(ch, _)| symbol_belongs_to_pack(ch.as_str(), pack_id))
    }) {
        return true;
    }
    sub.nested_subordinates
        .iter()
        .any(|nested| subordinate_belongs_to_pack(nested, pack_id))
}

/// Parse a current-schema (`SAVE_SCHEMA`) save and verify extension pins against
/// `mounted` manifests in one lossless pass.
pub fn load_current_and_verify_bytes(
    bytes: &[u8],
    mounted: &[ExtensionPackManifest],
) -> Result<SaveLoadOutcome, BuilderError> {
    let envelope = parse_current_envelope_bytes(bytes)?;
    let (diagnostics, audit_notices, domain_status) =
        evaluate_extension_quarantine(&envelope, mounted);
    Ok(SaveLoadOutcome {
        envelope,
        migrated_from_schema: None,
        diagnostics,
        audit_notices,
        domain_status,
    })
}
