//! Member management, mounted under /api/admin. The permission guard is always the first
//! extractor so 401/403 win over id parsing and body validation.
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::Router;

use super::input::{
    parse_list, validate_reason, validate_sanction, RejectBody, SanctionBody, MAX_REJECT_REASON,
};
use super::service;
use super::views::{CountsView, HistoryEntry, MemberPage, MemberView};
use crate::auth::guard::{Perm, PermAny, PlayersApprove, PlayersBan};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;
use crate::tournaments::routes::parse_id;

type Reader = PermAny<PlayersApprove, PlayersBan>;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/members", get(list))
        .route("/members/counts", get(counts))
        .route("/members/{id}/approve", post(approve))
        .route("/members/{id}/reject", post(reject))
        .route("/members/{id}/ban", post(ban))
        .route("/members/{id}/unban", post(unban))
        .route("/members/{id}/warn", post(warn))
        .route("/members/{id}/history", get(history))
}

fn member_id(raw: &str) -> Result<i32, AppError> {
    i32::try_from(parse_id(raw)?).map_err(|_| AppError::NotFound("resource not found".into()))
}

async fn list(
    _perm: Reader,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<ApiResponse<MemberPage>, AppError> {
    let params = parse_list(&q)?;
    Ok(ApiResponse::new(service::list(&state.pool, &params).await?))
}

async fn counts(
    _perm: Reader,
    State(state): State<AppState>,
) -> Result<ApiResponse<CountsView>, AppError> {
    Ok(ApiResponse::new(service::counts(&state.pool).await?))
}

async fn approve(
    perm: Perm<PlayersApprove>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<MemberView>, AppError> {
    let id = member_id(&id)?;
    let view = service::approve(&state.pool, &perm.auth, id).await?;
    Ok(ApiResponse::new(view))
}

async fn reject(
    perm: Perm<PlayersApprove>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<RejectBody>,
) -> Result<ApiResponse<MemberView>, AppError> {
    let id = member_id(&id)?;
    let reason = validate_reason(&body.reason, MAX_REJECT_REASON)?;
    let view = service::reject(&state.pool, &perm.auth, id, &reason).await?;
    Ok(ApiResponse::new(view))
}

async fn ban(
    perm: Perm<PlayersBan>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<SanctionBody>,
) -> Result<ApiResponse<MemberView>, AppError> {
    let id = member_id(&id)?;
    let sanction = validate_sanction(body)?;
    let view = service::ban(&state.pool, &perm.auth, id, &sanction).await?;
    Ok(ApiResponse::new(view))
}

async fn unban(
    perm: Perm<PlayersBan>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<MemberView>, AppError> {
    let id = member_id(&id)?;
    Ok(ApiResponse::new(
        service::unban(&state.pool, &perm.auth, id).await?,
    ))
}

async fn warn(
    perm: Perm<PlayersBan>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<SanctionBody>,
) -> Result<StatusCode, AppError> {
    let id = member_id(&id)?;
    let sanction = validate_sanction(body)?;
    service::warn(&state.pool, &perm.auth, id, &sanction).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn history(
    _perm: Perm<PlayersBan>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<Vec<HistoryEntry>>, AppError> {
    let id = member_id(&id)?;
    Ok(ApiResponse::new(service::history(&state.pool, id).await?))
}
