//! Structured error hierarchy for pure domain operations in `pcgen-core`.

/// Convenience result alias for typed `pcgen-core` operations.
pub type CoreResult<T> = Result<T, CoreError>;

/// Structured error returned by pure domain operations in `pcgen-core`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CoreError {
    /// Caller supplied an invalid, malformed, or out-of-range input or path.
    #[error("{0}")]
    InvalidInput(String),

    /// Required acquisition history or supporting domain evidence is absent.
    #[error("{0}")]
    MissingEvidence(String),

    /// Checked numeric or counter arithmetic overflowed safe bounds.
    #[error("{0}")]
    ArithmeticOverflow(String),

    /// A domain rule precondition, replay invariant, or state constraint failed.
    #[error("{0}")]
    RuleViolation(String),
}

impl CoreError {
    /// Construct a [`CoreError::InvalidInput`] error.
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }

    /// Construct a [`CoreError::MissingEvidence`] error.
    pub fn missing_evidence(message: impl Into<String>) -> Self {
        Self::MissingEvidence(message.into())
    }

    /// Construct a [`CoreError::ArithmeticOverflow`] error.
    pub fn overflow(message: impl Into<String>) -> Self {
        Self::ArithmeticOverflow(message.into())
    }

    /// Construct a [`CoreError::RuleViolation`] error.
    pub fn rule_violation(message: impl Into<String>) -> Self {
        Self::RuleViolation(message.into())
    }

    /// Inner diagnostic message without extra framing.
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidInput(msg)
            | Self::MissingEvidence(msg)
            | Self::ArithmeticOverflow(msg)
            | Self::RuleViolation(msg) => msg.as_str(),
        }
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
    fn core_error_satisfies_standard_error_traits_and_preserves_messages() {
        assert_error_traits::<CoreError>();

        let cases = [
            (
                CoreError::invalid_input("slot path must not be empty"),
                "slot path must not be empty",
            ),
            (
                CoreError::missing_evidence("Acquisition history is missing"),
                "Acquisition history is missing",
            ),
            (
                CoreError::overflow("Action budget overflow"),
                "Action budget overflow",
            ),
            (
                CoreError::rule_violation("No Standard action available"),
                "No Standard action available",
            ),
        ];

        for (err, expected) in cases {
            assert_eq!(err.to_string(), expected);
            assert_eq!(err.message(), expected);
        }
    }
}
