//! Role administration, mounted under /api/admin. Every route needs `roles.manage`; the guard is
//! the first extractor so 401/403 win over id parsing and body validation.
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::routing::{get, put};
use axum::Router;

use super::input::{parse_page, parse_roles, AssignBody};
use super::service;
use super::views::{catalog, AssignmentPage, AssignmentView, CatalogView};
use crate::auth::guard::{Perm, RolesManage};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;
use crate::tournaments::input::like_pattern;
use crate::tournaments::routes::parse_id;

const DEFAULT_LIMIT: i64 = 20;
const MAX_LIMIT: i64 = 50;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/roles", get(catalogue))
        .route("/roles/assignments", get(assignments))
        .route("/roles/assignments/{player_id}", put(assign))
        .merge(crate::audit::router())
}

async fn catalogue(_perm: Perm<RolesManage>) -> ApiResponse<CatalogView> {
    ApiResponse::new(catalog())
}

async fn assignments(
    _perm: Perm<RolesManage>,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<ApiResponse<AssignmentPage>, AppError> {
    let (cursor, limit) = parse_page(
        q.get("cursor").map(String::as_str),
        q.get("limit").map(String::as_str),
        DEFAULT_LIMIT,
        MAX_LIMIT,
    )?;
    let pattern = q.get("q").and_then(|v| like_pattern(v));
    let page = service::list(&state.pool, cursor, limit, pattern.as_deref()).await?;
    Ok(ApiResponse::new(page))
}

async fn assign(
    perm: Perm<RolesManage>,
    State(state): State<AppState>,
    Path(player_id): Path<String>,
    ApiJson(body): ApiJson<AssignBody>,
) -> Result<ApiResponse<AssignmentView>, AppError> {
    let target = i32::try_from(parse_id(&player_id)?)
        .map_err(|_| AppError::NotFound("resource not found".into()))?;
    let roles = parse_roles(&body.roles)?;
    let view = service::assign(&state.pool, perm.auth.player_id, target, &roles).await?;
    Ok(ApiResponse::new(view))
}
