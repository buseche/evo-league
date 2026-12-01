use axum::extract::State;
use axum::routing::get;
use axum::Router;

use super::{repo, views::StatusView};
use crate::auth::extractors::CurrentUser;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/status", get(status))
}

// Polled by every open tab: one LIMIT 1 query, no joins, no writes.
async fn status(
    _user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<StatusView>, AppError> {
    let view = repo::find_stats(&state.pool)
        .await?
        .map_or_else(StatusView::empty, Into::into);
    Ok(ApiResponse::new(view))
}
