//! Typed error definitions for externalized legacy save migration.

use pcgen_builder::BuilderError;
use thiserror::Error;

/// Typed result alias for legacy save migration operations.
pub type MigrateResult<T> = Result<T, MigrateError>;

/// Errors returned while inspecting, upcasting, or writing legacy native saves.
#[derive(Debug, Error)]
pub enum MigrateError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("builder: {0}")]
    Builder(#[from] BuilderError),
    #[error("unsupported save schema {found} (supported range: {min}..={max})")]
    UnsupportedSchema { found: u32, min: u32, max: u32 },
    #[error("malformed save payload: {0}")]
    MalformedEnvelope(&'static str),
    #[error("malformed legacy field `{path}`: {source}")]
    MalformedLegacyField {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed rebuilding build projection after migration: {0}")]
    BuildProjection(String),
    #[error("invalid migration output options: {0}")]
    InvalidOutputOptions(String),
}

impl MigrateError {
    /// True when the underlying failure is a missing character record in a repository.
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::Builder(BuilderError::NotFound(_)))
    }
}
