//! Structured error hierarchy for `pcgen-engine`.
//!
//! [`EngineError`] provides a fully typed error vocabulary across the runtime
//! engine with an explicit, exhaustive mapping to
//! [`pcgen_core::build::DecisionStatus`] and direct `From` conversions from
//! `pcgen-core` and `pcgen-formula` errors.

use pcgen_core::build::{DecisionStatus, RuleDecision};
use pcgen_core::{CoreError, RationalError};
use pcgen_formula::FormulaError;

/// Convenience result alias for typed engine operations.
pub type EngineResult<T> = Result<T, EngineError>;

/// Structured error returned by `pcgen-engine` operations.
///
/// Every variant maps exhaustively to a non-`Satisfied` [`DecisionStatus`]
/// via [`EngineError::decision_status`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    /// Caller supplied an invalid, unknown, or out-of-range argument or request.
    ///
    /// Maps to [`DecisionStatus::Failed`].
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Required acquisition history, actor registration, or supporting evidence
    /// is absent, preventing the engine from certifying a rule step.
    ///
    /// Maps to [`DecisionStatus::MissingEvidence`].
    #[error("missing evidence: {0}")]
    MissingEvidence(String),

    /// Rule semantics are ambiguous or require an explicit table/DM ruling
    /// before deterministic resolution can proceed.
    ///
    /// Maps to [`DecisionStatus::NeedsRuling`].
    #[error("needs ruling: {0}")]
    NeedsRuling(String),

    /// Requested mechanic, timing form, or rule interaction is outside current
    /// engine implementation coverage.
    ///
    /// Maps to [`DecisionStatus::NotImplemented`].
    #[error("not implemented: {0}")]
    NotImplemented(String),

    /// Compiled rulepack or embedded static rule/case data is missing,
    /// malformed, or uses an unsupported schema version.
    ///
    /// Maps to [`DecisionStatus::Failed`] because corrupted or missing static
    /// rule data prevents deterministic evaluation (distinct from missing
    /// character-level historical evidence).
    #[error("rule data error: {0}")]
    RuleData(String),

    /// Formula parsing or runtime evaluation failed.
    ///
    /// Maps to [`DecisionStatus::Failed`].
    #[error("formula error: {0}")]
    Formula(String),

    /// Checked integer or counter arithmetic overflowed safe runtime bounds.
    ///
    /// Maps to [`DecisionStatus::Failed`].
    #[error("arithmetic overflow: {0}")]
    ArithmeticOverflow(String),

    /// A game-rule precondition, state invariant, or legality constraint was
    /// violated.
    ///
    /// Maps to [`DecisionStatus::Failed`].
    #[error("rule failure: {0}")]
    RuleFailure(String),
}

impl EngineError {
    /// Construct an [`EngineError::InvalidInput`] error.
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }

    /// Construct an [`EngineError::MissingEvidence`] error.
    pub fn missing_evidence(message: impl Into<String>) -> Self {
        Self::MissingEvidence(message.into())
    }

    /// Construct an [`EngineError::NeedsRuling`] error.
    pub fn needs_ruling(message: impl Into<String>) -> Self {
        Self::NeedsRuling(message.into())
    }

    /// Construct an [`EngineError::NotImplemented`] error.
    pub fn not_implemented(message: impl Into<String>) -> Self {
        Self::NotImplemented(message.into())
    }

    /// Construct an [`EngineError::RuleData`] error.
    pub fn rule_data(message: impl Into<String>) -> Self {
        Self::RuleData(message.into())
    }

    /// Construct an [`EngineError::Formula`] error.
    pub fn formula(message: impl Into<String>) -> Self {
        Self::Formula(message.into())
    }

    /// Construct an [`EngineError::ArithmeticOverflow`] error describing the
    /// computation that overflowed.
    pub fn overflow(context: impl Into<String>) -> Self {
        Self::ArithmeticOverflow(context.into())
    }

    /// Construct an [`EngineError::RuleFailure`] error.
    pub fn rule_failure(message: impl Into<String>) -> Self {
        Self::RuleFailure(message.into())
    }

    /// Inner error detail without the category prefix added by `Display`.
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidInput(msg)
            | Self::MissingEvidence(msg)
            | Self::NeedsRuling(msg)
            | Self::NotImplemented(msg)
            | Self::RuleData(msg)
            | Self::Formula(msg)
            | Self::ArithmeticOverflow(msg)
            | Self::RuleFailure(msg) => msg.as_str(),
        }
    }

    /// Exhaustive mapping from this engine error to [`DecisionStatus`].
    ///
    /// Zero wildcards: adding a new `EngineError` variant forces an explicit
    /// classification decision here.
    pub fn decision_status(&self) -> DecisionStatus {
        match self {
            Self::InvalidInput(_) => DecisionStatus::Failed,
            Self::MissingEvidence(_) => DecisionStatus::MissingEvidence,
            Self::NeedsRuling(_) => DecisionStatus::NeedsRuling,
            Self::NotImplemented(_) => DecisionStatus::NotImplemented,
            Self::RuleData(_) => DecisionStatus::Failed,
            Self::Formula(_) => DecisionStatus::Failed,
            Self::ArithmeticOverflow(_) => DecisionStatus::Failed,
            Self::RuleFailure(_) => DecisionStatus::Failed,
        }
    }

    /// Pair the mapped [`DecisionStatus`] with the formatted diagnostic message.
    pub fn to_decision_outcome(&self) -> (DecisionStatus, String) {
        (self.decision_status(), self.to_string())
    }

    /// Convert this error into a [`RuleDecision`] audit record.
    pub fn to_rule_decision(
        &self,
        level: u32,
        subject: impl Into<String>,
        source: Option<String>,
    ) -> RuleDecision {
        RuleDecision {
            level,
            subject: subject.into(),
            status: self.decision_status(),
            tags: Vec::new(),
            explanation: self.to_string(),
            source,
        }
    }
}

impl From<FormulaError> for EngineError {
    fn from(error: FormulaError) -> Self {
        Self::Formula(error.to_string())
    }
}

impl From<CoreError> for EngineError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::InvalidInput(msg) => Self::InvalidInput(msg),
            CoreError::MissingEvidence(msg) => Self::MissingEvidence(msg),
            CoreError::ArithmeticOverflow(msg) => Self::ArithmeticOverflow(msg),
            CoreError::RuleViolation(msg) => Self::RuleFailure(msg),
        }
    }
}

impl From<RationalError> for EngineError {
    fn from(error: RationalError) -> Self {
        match error {
            RationalError::ZeroDenominator => Self::InvalidInput(error.to_string()),
            RationalError::Overflow => Self::ArithmeticOverflow(error.to_string()),
        }
    }
}

impl From<&EngineError> for DecisionStatus {
    fn from(error: &EngineError) -> Self {
        error.decision_status()
    }
}

impl From<EngineError> for DecisionStatus {
    fn from(error: EngineError) -> Self {
        error.decision_status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_error_traits<
        T: std::error::Error + Send + Sync + Clone + PartialEq + Eq + 'static,
    >() {
    }

    #[test]
    fn engine_error_satisfies_standard_error_and_concurrency_traits() {
        assert_error_traits::<EngineError>();
    }

    #[test]
    fn every_variant_formats_and_maps_to_expected_decision_status() {
        let cases = [
            (
                EngineError::invalid_input("unknown case `bogus`"),
                "invalid input: unknown case `bogus`",
                "unknown case `bogus`",
                DecisionStatus::Failed,
            ),
            (
                EngineError::missing_evidence("acquisition history is absent"),
                "missing evidence: acquisition history is absent",
                "acquisition history is absent",
                DecisionStatus::MissingEvidence,
            ),
            (
                EngineError::needs_ruling("equal temporary HP with different durations"),
                "needs ruling: equal temporary HP with different durations",
                "equal temporary HP with different durations",
                DecisionStatus::NeedsRuling,
            ),
            (
                EngineError::not_implemented("Sanctum Spell location context"),
                "not implemented: Sanctum Spell location context",
                "Sanctum Spell location context",
                DecisionStatus::NotImplemented,
            ),
            (
                EngineError::rule_data("embedded dataset failed to parse"),
                "rule data error: embedded dataset failed to parse",
                "embedded dataset failed to parse",
                DecisionStatus::Failed,
            ),
            (
                EngineError::formula("unknown variable 'X' at position 0"),
                "formula error: unknown variable 'X' at position 0",
                "unknown variable 'X' at position 0",
                DecisionStatus::Failed,
            ),
            (
                EngineError::overflow("conditional spell save bonus"),
                "arithmetic overflow: conditional spell save bonus",
                "conditional spell save bonus",
                DecisionStatus::Failed,
            ),
            (
                EngineError::rule_failure("Spellguard requires level 4"),
                "rule failure: Spellguard requires level 4",
                "Spellguard requires level 4",
                DecisionStatus::Failed,
            ),
        ];

        for (error, expected_display, expected_message, expected_status) in cases {
            assert_eq!(error.to_string(), expected_display);
            assert_eq!(error.message(), expected_message);
            assert_eq!(error.decision_status(), expected_status);
            assert_eq!(DecisionStatus::from(&error), expected_status);
            assert_eq!(DecisionStatus::from(error.clone()), expected_status);
            assert_eq!(
                error.to_decision_outcome(),
                (expected_status, expected_display.to_string())
            );
            let decision =
                error.to_rule_decision(7, "Test Subject", Some("Core Rulebook".to_string()));
            assert_eq!(decision.level, 7);
            assert_eq!(decision.subject, "Test Subject");
            assert_eq!(decision.status, expected_status);
            assert_eq!(decision.explanation, expected_display);
            assert_eq!(decision.source.as_deref(), Some("Core Rulebook"));
            assert!(decision.tags.is_empty());
        }
    }

    #[test]
    fn core_error_converts_to_matching_engine_variants() {
        let invalid = EngineError::from(CoreError::invalid_input("bad slot path"));
        assert_eq!(invalid, EngineError::InvalidInput("bad slot path".into()));
        assert_eq!(invalid.decision_status(), DecisionStatus::Failed);

        let missing = EngineError::from(CoreError::missing_evidence("history absent"));
        assert_eq!(
            missing,
            EngineError::MissingEvidence("history absent".into())
        );
        assert_eq!(missing.decision_status(), DecisionStatus::MissingEvidence);

        let overflow = EngineError::from(CoreError::overflow("preparation count"));
        assert_eq!(
            overflow,
            EngineError::ArithmeticOverflow("preparation count".into())
        );
        assert_eq!(overflow.decision_status(), DecisionStatus::Failed);

        let violation = EngineError::from(CoreError::rule_violation("no standard action"));
        assert_eq!(
            violation,
            EngineError::RuleFailure("no standard action".into())
        );
        assert_eq!(violation.decision_status(), DecisionStatus::Failed);
    }

    #[test]
    fn formula_error_converts_via_question_mark() {
        fn parse_bad_formula() -> EngineResult<pcgen_formula::Formula> {
            let parsed = pcgen_formula::Formula::parse("1 + * 2")?;
            Ok(parsed)
        }

        let Err(err) = parse_bad_formula() else {
            panic!("malformed formula must fail");
        };
        assert!(matches!(err, EngineError::Formula(_)));
        assert_eq!(err.decision_status(), DecisionStatus::Failed);
        assert!(err.to_string().starts_with("formula error: "));
    }

    #[test]
    fn rational_error_converts_to_specific_engine_variants() {
        let zero = EngineError::from(RationalError::ZeroDenominator);
        assert!(matches!(zero, EngineError::InvalidInput(_)));
        assert_eq!(zero.decision_status(), DecisionStatus::Failed);

        let overflow = EngineError::from(RationalError::Overflow);
        assert!(matches!(overflow, EngineError::ArithmeticOverflow(_)));
        assert_eq!(overflow.decision_status(), DecisionStatus::Failed);
    }
}
