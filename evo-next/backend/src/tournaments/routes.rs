//! Player-facing tournament routes (any authenticated user).
use axum::extract::{Path, State};
use axum::routing::get;
use axum::Router;

use super::views::{DetailView, MyTournamentView, TournamentView};
use super::{detail, repo};
use crate::auth::extractors::CurrentUser;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route("/{id}", get(show))
}

/// Mounted under /api/me next to the players routes.
pub fn me_router() -> Router<AppState> {
    Router::new().route("/tournaments", get(mine))
}

/// Unparseable ids are a 404, like any other missing resource, not an extractor-specific 400.
pub fn parse_id(raw: &str) -> Result<i64, AppError> {
    raw.parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| AppError::NotFound("resource not found".into()))
}

async fn list(
    _user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<Vec<TournamentView>>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let rows = repo::list_tournaments(&mut conn).await?;
    Ok(ApiResponse::new(rows.into_iter().map(Into::into).collect()))
}

async fn show(
    _user: CurrentUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<DetailView>, AppError> {
    let id = parse_id(&id)?;
    let mut conn = state.pool.acquire().await?;
    Ok(ApiResponse::new(detail::load(&mut conn, id).await?))
}

async fn mine(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<Vec<MyTournamentView>>, AppError> {
    let mut conn = state.pool.acquire().await?;
    let rows = repo::list_my_tournaments(&mut conn, user.id).await?;
    Ok(ApiResponse::new(rows.into_iter().map(Into::into).collect()))
}
