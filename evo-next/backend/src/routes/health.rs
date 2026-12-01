use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::state::AppState;

pub async fn health(State(state): State<AppState>) -> Response {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => ApiResponse::new(json!({ "status": "ok", "db": true })).into_response(),
        Err(e) => {
            tracing::error!(error = %e, "health check: database unreachable");
            AppError::problem_response(StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
        }
    }
}
