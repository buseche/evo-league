//! Admin tournament routes. `Perm<..>` is the first extractor everywhere so authentication and
//! authorization failures (401/403) win over body validation errors.
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::Router;

use super::entries_input::{validate_entries, EntriesBody};
use super::input::{
    like_pattern, parse_draw_mode, validate_new, validate_score, DrawBody, NewTournamentBody,
    ScoreBody,
};
use super::result_service::{record_result, RecordRequest, Source};
use super::routes::parse_id;
use super::views::{DetailView, PlayerHitView, TournamentView};
use super::{admin_service, advance_service, detail, repo};
use crate::auth::guard::{Perm, TournamentsManage};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/players", get(players))
        .route("/tournaments", post(create))
        .route("/tournaments/{id}", axum::routing::delete(remove))
        .route("/tournaments/{id}/reset", post(reset))
        .route("/tournaments/{id}/entries", put(entries))
        .route("/tournaments/{id}/draw", post(draw))
        .route("/tournaments/{id}/matches/{match_id}", put(score))
        .route("/tournaments/{id}/advance", post(advance))
        // Legacy alias of /advance, kept for existing API clients.
        .route("/tournaments/{id}/knockout", post(advance))
}

// Raw string query: a missing or empty q is an empty result, not an extractor error.
async fn players(
    _perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<ApiResponse<Vec<PlayerHitView>>, AppError> {
    let Some(pattern) = q.get("q").and_then(|v| like_pattern(v)) else {
        return Ok(ApiResponse::new(Vec::new()));
    };
    let mut conn = state.pool.acquire().await?;
    let rows = repo::search_players(&mut conn, &pattern).await?;
    Ok(ApiResponse::new(rows.into_iter().map(Into::into).collect()))
}

async fn create(
    perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<NewTournamentBody>,
) -> Result<(StatusCode, ApiResponse<TournamentView>), AppError> {
    let valid = validate_new(body)?;
    let view = admin_service::create(&state.pool, perm.auth.player_id, &valid).await?;
    Ok((StatusCode::CREATED, ApiResponse::new(view)))
}

async fn remove(
    perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    admin_service::delete(&state.pool, perm.auth.player_id, parse_id(&id)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reset(
    perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<DetailView>, AppError> {
    Ok(ApiResponse::new(
        admin_service::reset(&state.pool, perm.auth.player_id, parse_id(&id)?).await?,
    ))
}

async fn entries(
    _perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<EntriesBody>,
) -> Result<ApiResponse<DetailView>, AppError> {
    let id = parse_id(&id)?;
    let inputs = validate_entries(body)?;
    Ok(ApiResponse::new(
        admin_service::set_entries(&state.pool, id, &inputs).await?,
    ))
}

async fn draw(
    _perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<DrawBody>,
) -> Result<ApiResponse<DetailView>, AppError> {
    let id = parse_id(&id)?;
    let mode = parse_draw_mode(&body.mode)?;
    Ok(ApiResponse::new(
        admin_service::draw(&state.pool, id, mode).await?,
    ))
}

async fn score(
    _perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path((id, match_id)): Path<(String, String)>,
    ApiJson(body): ApiJson<ScoreBody>,
) -> Result<ApiResponse<DetailView>, AppError> {
    let (id, match_id) = (parse_id(&id)?, parse_id(&match_id)?);
    let input = validate_score(body)?;
    let req = RecordRequest {
        tournament_id: id,
        match_id,
        input,
        source: Source::Manual,
        link: None,
    };
    record_result(&state.pool, &req).await?;
    let mut conn = state.pool.acquire().await?;
    Ok(ApiResponse::new(detail::load(&mut conn, id).await?))
}

async fn advance(
    _perm: Perm<TournamentsManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<DetailView>, AppError> {
    Ok(ApiResponse::new(
        advance_service::advance_to_final(&state.pool, parse_id(&id)?).await?,
    ))
}
