//! Public first-run endpoints. Once setup is over every route except /status answers 404, so
//! the wizard leaves no surface behind.
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use super::views::{ChecksView, CompleteView, StatusView};
use super::{checks, service, state};
use crate::auth::context;
use crate::auth::limiter::now_secs;
use crate::auth::routes::{start_session, with_cookie};
use crate::auth::service as auth_service;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;

const MAX_BODY_BYTES: usize = 16 * 1024;
const TOKEN_HEADER: &str = "x-setup-token";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(status))
        .route("/verify", post(verify))
        .route("/checks", get(run_checks))
        .route("/complete", post(complete))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

#[derive(Deserialize)]
struct TokenBody {
    token: String,
}

#[derive(Deserialize)]
struct CompleteBody {
    token: String,
    name: String,
    password: String,
    serial: Option<String>,
}

async fn ensure_required(app: &AppState) -> Result<(), AppError> {
    if state::setup_required(&app.pool).await? {
        Ok(())
    } else {
        Err(AppError::NotFound("resource not found".into()))
    }
}

fn limiter_key(headers: &HeaderMap) -> String {
    let ip = auth_service::client_ip(headers)
        .map(|i| i.to_string())
        .unwrap_or_default();
    format!("setup|{ip}")
}

/// Shares the login limiter: wrong guesses per client IP are throttled, successes are not
/// counted so a legitimate operator is never locked out by earlier typos.
fn authorize(app: &AppState, headers: &HeaderMap, candidate: &str) -> Result<(), AppError> {
    let key = limiter_key(headers);
    if app.login_limiter.is_blocked(&key, now_secs()) {
        return Err(AppError::TooManyRequests(
            "too many failed attempts, try again later".into(),
        ));
    }
    if app.setup_token.matches(candidate) {
        return Ok(());
    }
    app.login_limiter.record_failure(&key, now_secs());
    Err(AppError::Unauthorized("invalid setup token".into()))
}

fn request_is_https(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"))
}

async fn status(State(app): State<AppState>) -> Result<ApiResponse<StatusView>, AppError> {
    let required = state::setup_required(&app.pool).await?;
    Ok(ApiResponse::new(StatusView { required }))
}

async fn verify(
    State(app): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<TokenBody>,
) -> Result<ApiResponse<serde_json::Value>, AppError> {
    ensure_required(&app).await?;
    authorize(&app, &headers, &body.token)?;
    Ok(ApiResponse::new(json!({})))
}

async fn run_checks(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<ApiResponse<ChecksView>, AppError> {
    ensure_required(&app).await?;
    let candidate = headers
        .get(TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    authorize(&app, &headers, candidate)?;
    let list = checks::run_all(&app, request_is_https(&headers)).await;
    let can_continue = checks::can_continue(&list);
    Ok(ApiResponse::new(ChecksView {
        checks: list,
        can_continue,
    }))
}

async fn complete(
    State(app): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CompleteBody>,
) -> Result<Response, AppError> {
    ensure_required(&app).await?;
    authorize(&app, &headers, &body.token)?;
    let prepared = service::prepare(body.name, body.password, body.serial)?;
    let name = prepared.name.clone();
    let ip = auth_service::client_ip(&headers)
        .map(|i| i.to_string())
        .unwrap_or_default();
    let id = service::complete(&app, prepared, ip).await?;
    let ctx = context::load(&app.pool, id, name).await?;
    let cookie = start_session(&app, id).await?;
    let view = CompleteView {
        id,
        name: ctx.name,
        roles: ctx.roles.iter().map(|r| r.as_str()).collect(),
        permissions: ctx.permissions.iter().map(|p| p.as_str()).collect(),
    };
    Ok(with_cookie(
        cookie,
        (StatusCode::CREATED, ApiResponse::new(view)).into_response(),
    ))
}
