//! Local JSON API modules and shared response / structured error helpers.

pub(crate) mod characters;
pub(crate) mod curated;
pub(crate) mod dto;
pub(crate) mod options;

use axum::{http::StatusCode, response::IntoResponse, Json};
use pcgen_engine::EngineError;

pub use curated::apply_overrides;
pub use dto::*;

pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok"}))
}

pub(crate) fn api_error(
    status: StatusCode,
    message: impl Into<String>,
) -> axum::response::Response {
    api_error_structured(status, message, None, None)
}

pub(crate) fn api_error_structured(
    status: StatusCode,
    message: impl Into<String>,
    decision_status: Option<&'static str>,
    code: Option<&'static str>,
) -> axum::response::Response {
    (
        status,
        Json(ApiError {
            error: message.into(),
            decision_status: decision_status.map(str::to_owned),
            code: code.map(str::to_owned),
        }),
    )
        .into_response()
}

/// Map a typed [`EngineError`] to its HTTP status, [`DecisionStatus`] tag, and machine code.
pub(crate) fn classify_engine_error(
    error: &EngineError,
) -> (StatusCode, &'static str, &'static str) {
    match error {
        EngineError::InvalidInput(_) => (StatusCode::BAD_REQUEST, "Failed", "invalid_input"),
        EngineError::MissingEvidence(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "MissingEvidence",
            "missing_evidence",
        ),
        EngineError::NeedsRuling(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "NeedsRuling",
            "needs_ruling",
        ),
        EngineError::NotImplemented(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "NotImplemented",
            "not_implemented",
        ),
        EngineError::RuleData(_) => (StatusCode::UNPROCESSABLE_ENTITY, "Failed", "rule_data"),
        EngineError::Formula(_) => (StatusCode::UNPROCESSABLE_ENTITY, "Failed", "formula"),
        EngineError::ArithmeticOverflow(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Failed",
            "arithmetic_overflow",
        ),
        EngineError::RuleFailure(_) => (StatusCode::UNPROCESSABLE_ENTITY, "Failed", "rule_failure"),
    }
}

pub(crate) fn blocking_api_response(
    result: Result<Result<axum::response::Response, (StatusCode, String)>, tokio::task::JoinError>,
) -> axum::response::Response {
    match result {
        Ok(Ok(response)) => response,
        Ok(Err((status, message))) => {
            let code = if status == StatusCode::CONFLICT {
                Some("stale_revision")
            } else {
                None
            };
            api_error_structured(status, message, None, code)
        }
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}
