//! Admin lobby routes, mounted under /api/admin. `AdminUser` is the first extractor everywhere
//! so 401/403 win over body validation and 404 id parsing.
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::Router;

use super::input::{LobbyBody, OrderBody, RestartBody};
use super::service;
use super::views::{LobbiesView, LobbyView, RestartView};
use crate::auth::extractors::AdminUser;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;
use crate::tournaments::routes::parse_id;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/lobbies", get(list).post(create))
        .route("/lobbies/order", put(reorder))
        .route("/lobbies/import-running", post(import_running))
        .route("/lobbies/{id}", put(update).delete(remove))
        .route("/server/restart", post(restart))
}

async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<LobbiesView>, AppError> {
    Ok(ApiResponse::new(service::overview(&state).await?))
}

async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<LobbyBody>,
) -> Result<(StatusCode, ApiResponse<LobbyView>), AppError> {
    let view = service::create(&state.pool, body.validate()?).await?;
    Ok((StatusCode::CREATED, ApiResponse::new(view)))
}

async fn update(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<LobbyBody>,
) -> Result<ApiResponse<LobbyView>, AppError> {
    let id = parse_id(&id)?;
    Ok(ApiResponse::new(
        service::update(&state.pool, id, body.validate()?).await?,
    ))
}

async fn remove(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    service::delete(&state.pool, parse_id(&id)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reorder(
    _admin: AdminUser,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<OrderBody>,
) -> Result<ApiResponse<LobbiesView>, AppError> {
    service::reorder(&state.pool, &body.ids).await?;
    Ok(ApiResponse::new(service::overview(&state).await?))
}

async fn import_running(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<(StatusCode, ApiResponse<LobbiesView>), AppError> {
    service::import_running(&state.pool).await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::new(service::overview(&state).await?),
    ))
}

async fn restart(
    _admin: AdminUser,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<RestartBody>,
) -> Result<(StatusCode, ApiResponse<RestartView>), AppError> {
    if !body.confirm {
        return Err(AppError::Unprocessable("confirm must be true".into()));
    }
    Ok((
        StatusCode::ACCEPTED,
        ApiResponse::new(service::restart(&state).await?),
    ))
}
