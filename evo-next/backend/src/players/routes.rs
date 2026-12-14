use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::Router;

use super::{repo, service, views};
use crate::auth::extractors::CurrentUser;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/profiles", get(profiles))
        .route("/matches", get(matches))
        .route("/summary", get(summary))
}

async fn profiles(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<Vec<views::ProfileView>>, AppError> {
    let rows = repo::find_profiles(&state.pool, user.id).await?;
    Ok(ApiResponse::new(rows.into_iter().map(Into::into).collect()))
}

// Query params are read as raw strings: axum's typed Query would answer 400, the contract wants 422.
async fn matches(
    user: CurrentUser,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<ApiResponse<views::MatchPage>, AppError> {
    let params = service::parse_page_params(
        q.get("cursor").map(String::as_str),
        q.get("limit").map(String::as_str),
    )?;
    let fetched =
        repo::find_match_page(&state.pool, user.id, params.cursor, params.limit + 1).await?;
    let (rows, next_cursor) = service::slice_page(fetched, params.limit, |r| r.id);
    let rows = service::dedupe_by_match(rows);
    let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let participants = repo::find_participants(&state.pool, &ids).await?;
    let teams = repo::find_team_names(&state.pool, &ids).await?;
    let settings = repo::find_match_settings(&state.pool, &ids).await?;
    let items = service::assemble_items(rows, participants, teams, settings);
    Ok(ApiResponse::new(views::MatchPage { items, next_cursor }))
}

async fn summary(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<views::SummaryView>, AppError> {
    let row = repo::find_summary(&state.pool, user.id).await?;
    Ok(ApiResponse::new(row.into()))
}
