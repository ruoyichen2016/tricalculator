//! Shared error boundary and domain-attributed diagnostic sink for derived evaluation.
//! A failed contribution is reported as unavailable in its owning [`SnapshotDomain`];
//! callers may retain valid contributions in independent domains.
use crate::effects::EffectState;
use crate::snapshot::SnapshotDomain;
use pcgen_formula::FormulaError;
use std::collections::BTreeMap;

/// Accumulates flat and domain-attributed diagnostics without duplicates.
#[derive(Debug, Clone, Default)]
pub(crate) struct DiagnosticSink {
    pub(crate) diagnostics: Vec<String>,
    pub(crate) domain_diagnostics: BTreeMap<SnapshotDomain, Vec<String>>,
}

impl DiagnosticSink {
    pub(crate) fn push(&mut self, domain: SnapshotDomain, message: impl Into<String>) {
        let message = message.into();
        if !self.diagnostics.contains(&message) {
            self.diagnostics.push(message.clone());
        }
        let bucket = self.domain_diagnostics.entry(domain).or_default();
        if !bucket.contains(&message) {
            bucket.push(message);
        }
    }

    pub(crate) fn extend<I: IntoIterator<Item = String>>(
        &mut self,
        domain: SnapshotDomain,
        messages: I,
    ) {
        for message in messages {
            self.push(domain, message);
        }
    }

    pub(crate) fn push_many(&mut self, domains: &[SnapshotDomain], message: impl Into<String>) {
        let message = message.into();
        if !self.diagnostics.contains(&message) {
            self.diagnostics.push(message.clone());
        }
        for &domain in domains {
            let bucket = self.domain_diagnostics.entry(domain).or_default();
            if !bucket.contains(&message) {
                bucket.push(message.clone());
            }
        }
    }

    /// Run a diagnostic-emitting helper using a local `Vec<String>` and route
    /// any emitted diagnostics to `domain`.
    pub(crate) fn record_for<R>(
        &mut self,
        domain: SnapshotDomain,
        f: impl FnOnce(&mut Vec<String>) -> R,
    ) -> R {
        let mut local = Vec::new();
        let output = f(&mut local);
        self.extend(domain, local);
        output
    }

    /// Run a diagnostic-emitting helper and route any emitted diagnostics to
    /// every domain in `domains`.
    pub(crate) fn record_for_many<R>(
        &mut self,
        domains: &[SnapshotDomain],
        f: impl FnOnce(&mut Vec<String>) -> R,
    ) -> R {
        let mut local = Vec::new();
        let output = f(&mut local);
        for message in local {
            self.push_many(domains, message);
        }
        output
    }

    /// Merge domain-attributed and flat diagnostics from an [`EffectState`].
    pub(crate) fn merge_effect_state(&mut self, state: &EffectState) {
        for (&domain, messages) in &state.domain_diagnostics {
            for message in messages {
                self.push(domain, message.clone());
            }
        }
        for message in &state.diagnostics {
            if !state
                .domain_diagnostics
                .values()
                .any(|bucket| bucket.contains(message))
            {
                self.push(SnapshotDomain::General, message.clone());
            }
        }
    }

    pub(crate) fn domain_messages(&self, domain: SnapshotDomain) -> &[String] {
        self.domain_diagnostics
            .get(&domain)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

pub(crate) fn context(error: FormulaError, owner: &str, expression: &str) -> FormulaError {
    FormulaError {
        message: format!("{owner}: formula `{expression}` failed: {}", error.message),
        position: error.position,
    }
}

pub(crate) fn report<T>(
    result: Result<T, FormulaError>,
    diagnostics: &mut Vec<String>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            let message = format!(
                "{}; derived value unavailable (snapshot is incomplete)",
                error
            );
            if !diagnostics.contains(&message) {
                diagnostics.push(message);
            }
            None
        }
    }
}

pub(crate) fn report_in<T>(
    result: Result<T, FormulaError>,
    sink: &mut DiagnosticSink,
    domain: SnapshotDomain,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            let message = format!(
                "{}; derived value unavailable (snapshot is incomplete)",
                error
            );
            sink.push(domain, message);
            None
        }
    }
}
