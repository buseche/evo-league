use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use super::context::{self, AuthContext};
use super::extractors::{token_hash_from_headers, CurrentUser};
use super::limiter::now_secs;
use super::{hash6, repo, service, session};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::{is_json_content_type, ApiJson};
use crate::state::AppState;

const MAX_BODY_BYTES: usize = 16 * 1024;
const INVALID_CREDENTIALS: &str = "invalid credentials";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/change-password", post(change_password))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

#[derive(Deserialize)]
struct RegisterBody {
    name: String,
    password: String,
    serial: String,
    email: Option<String>,
}

#[derive(Deserialize)]
struct LoginBody {
    name: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangePasswordBody {
    current_password: String,
    new_password: String,
}

#[derive(Serialize)]
struct RegisterOut {
    id: i32,
    name: String,
    approved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeOut {
    id: i32,
    name: String,
    is_admin: bool,
    roles: Vec<&'static str>,
    permissions: Vec<&'static str>,
}

impl From<AuthContext> for MeOut {
    fn from(c: AuthContext) -> Self {
        let is_admin = c.is_admin();
        Self {
            id: c.player_id,
            name: c.name,
            is_admin,
            roles: c.roles.iter().map(|r| r.as_str()).collect(),
            permissions: c.permissions.iter().map(|p| p.as_str()).collect(),
        }
    }
}

pub(crate) fn with_cookie(cookie: String, res: impl IntoResponse) -> Response {
    let mut res = res.into_response();
    if let Ok(v) = cookie.parse() {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
    res
}

pub(crate) async fn start_session(state: &AppState, player_id: i32) -> Result<String, AppError> {
    let token = session::new_token().map_err(|e| AppError::Internal(format!("rng failed: {e}")))?;
    let ttl = u64::from(state.config.session_ttl_hours) * 3600;
    repo::create_session(&state.pool, &session::hash_token(&token), player_id, ttl).await?;
    Ok(session::session_cookie(
        &token,
        ttl,
        state.config.cookie_secure,
    ))
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<RegisterBody>,
) -> Result<Response, AppError> {
    service::validate_name(&body.name)?;
    service::validate_password(&body.password)?;
    let email = service::validate_email(body.email.as_deref())?;
    let serial = hash6::normalize_serial(&body.serial)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    let hash6 = hash6::compute_hash6(&serial, &body.name, &body.password)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;

    if repo::find_player_by_name(&state.pool, &body.name)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("name is already registered".into()));
    }
    if repo::hash6_exists(&state.pool, &hash6).await? {
        return Err(AppError::Conflict(
            "this serial is already registered for that name".into(),
        ));
    }

    let pwd = service::hash_password_async(body.password).await?;
    let approved = state.config.auto_approve;
    let joindate = now_secs() as i64;
    let ip = service::client_ip(&headers)
        .map(|i| i.to_string())
        .unwrap_or_default();
    let signup = hex::encode(Md5::digest(format!("{joindate}{}", body.name)));
    let new = repo::NewPlayer {
        name: &body.name,
        pwd: &pwd,
        approved: if approved { "yes" } else { "no" },
        joindate,
        email: email.as_deref().unwrap_or("n/a"),
        ip: &ip,
        serial6: &serial,
        hash6: &hash6,
        signup: &signup,
    };
    let id = match repo::insert_player(&state.pool, &new).await {
        Ok(id) => id,
        Err(e) if repo::is_unique_violation(&e) => {
            return Err(AppError::Conflict("name is already registered".into()))
        }
        Err(e) => return Err(e.into()),
    };

    let out = (
        StatusCode::CREATED,
        ApiResponse::new(RegisterOut {
            id,
            name: body.name,
            approved,
        }),
    );
    if approved {
        return Ok(with_cookie(start_session(&state, id).await?, out));
    }
    Ok(out.into_response())
}

fn limiter_key(headers: &HeaderMap, name: &str) -> String {
    let ip = service::client_ip(headers)
        .map(|i| i.to_string())
        .unwrap_or_default();
    format!("{ip}|{}", name.to_ascii_lowercase())
}

fn not_approved_message(player: &repo::PlayerRow) -> String {
    if player.rejected != 1 {
        return "account pending approval".into();
    }
    match player.reject_reason.trim() {
        "" => "registration rejected".into(),
        reason => format!("registration rejected: {reason}"),
    }
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Response, AppError> {
    let key = limiter_key(&headers, &body.name);
    if state.login_limiter.is_blocked(&key, now_secs()) {
        return Err(AppError::TooManyRequests(
            "too many failed attempts, try again later".into(),
        ));
    }
    let player = repo::find_player_by_name(&state.pool, &body.name).await?;
    let verified = match &player {
        Some(p) => service::verify_password_async(body.password, p.pwd.clone()).await?,
        None => {
            service::dummy_verify_async(body.password).await?;
            false
        }
    };
    let Some(player) = player.filter(|_| verified) else {
        state.login_limiter.record_failure(&key, now_secs());
        return Err(AppError::Unauthorized(INVALID_CREDENTIALS.into()));
    };
    // A ban clears `approved`, so the ban check must come first to say why access is denied.
    if repo::is_banned(&state.pool, &player.name).await? {
        return Err(AppError::Forbidden("account is banned".into()));
    }
    if player.approved.as_deref() != Some("yes") {
        return Err(AppError::Forbidden(not_approved_message(&player)));
    }
    state.login_limiter.clear(&key);
    let cookie = start_session(&state, player.player_id).await?;
    let ctx = context::load(&state.pool, player.player_id, player.name).await?;
    Ok(with_cookie(cookie, ApiResponse::new(MeOut::from(ctx))))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    // Bodyless POST is allowed (the SPA sends none), but any non-JSON body type is a form post.
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    if ct.is_some() && !is_json_content_type(ct) {
        return Err(AppError::UnsupportedMediaType(
            "Content-Type must be application/json".into(),
        ));
    }
    if let Some(hash) = token_hash_from_headers(&headers) {
        repo::delete_session(&state.pool, &hash).await?;
    }
    let cleared = session::clear_cookie(state.config.cookie_secure);
    Ok(with_cookie(cleared, StatusCode::NO_CONTENT))
}

async fn me(auth: AuthContext) -> ApiResponse<MeOut> {
    ApiResponse::new(auth.into())
}

async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiJson(body): ApiJson<ChangePasswordBody>,
) -> Result<Response, AppError> {
    service::validate_password(&body.new_password)?;
    let key = format!("cp|{}", user.id);
    if state.login_limiter.is_blocked(&key, now_secs()) {
        return Err(AppError::TooManyRequests(
            "too many failed attempts, try again later".into(),
        ));
    }
    let player = repo::find_player_by_id(&state.pool, user.id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    if !service::verify_password_async(body.current_password, player.pwd.clone()).await? {
        state.login_limiter.record_failure(&key, now_secs());
        return Err(AppError::Forbidden("current password is incorrect".into()));
    }
    // Accounts without a valid stored serial keep their hash6; only pwd changes.
    let new_hash6 = hash6::compute_hash6(&player.serial6, &player.name, &body.new_password).ok();
    let pwd = service::hash_password_async(body.new_password).await?;
    repo::update_credentials(&state.pool, player.player_id, &pwd, new_hash6.as_deref()).await?;
    repo::delete_other_sessions(&state.pool, player.player_id, &user.token_hash).await?;
    state.login_limiter.clear(&key);
    Ok(ApiResponse::new(serde_json::json!({ "changed": true })).into_response())
}
