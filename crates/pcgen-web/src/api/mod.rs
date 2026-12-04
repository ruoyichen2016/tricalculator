//! Local JSON API modules and shared response helpers.

pub(crate) mod characters;
pub(crate) mod curated;
pub(crate) mod dto;
pub(crate) mod options;

use axum::{http::StatusCode, response::IntoResponse, Json};

pub use curated::apply_overrides;
pub use dto::*;

pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok"}))
}

pub(crate) fn api_error(
    status: StatusCode,
    message: impl Into<String>,
) -> axum::response::Response {
    (
        status,
        Json(ApiError {
            error: message.into(),
        }),
    )
        .into_response()
}

pub(crate) fn blocking_api_response(
    result: Result<Result<axum::response::Response, (StatusCode, String)>, tokio::task::JoinError>,
) -> axum::response::Response {
    match result {
        Ok(Ok(response)) => response,
        Ok(Err((status, message))) => api_error(status, message),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("blocking task failed: {error}"),
        ),
    }
}
