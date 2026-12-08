//! `public_router` (mounted at /api) serves the anonymous countries list plus the member-only
//! player page and teams list (session required, no permission); `me_router` (mounted at /api/me) is owner-only. `CurrentUser` is the first extractor so
//! 401 wins over body validation, and its id is the only identity any handler uses.
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::Router;

use super::avatar::MAX_AVATAR_BYTES;
use super::countries::COUNTRIES;
use super::input::ProfileBody;
use super::serial::{self, SerialBody};
use super::service;
use super::views::{AvatarState, OwnerProfile, PublicProfile, TeamPick};
use crate::auth::extractors::CurrentUser;
use crate::branding::input::if_none_match_hits;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;
use crate::tournaments::routes::parse_id;

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/countries", get(countries))
        .route("/players/{id}", get(public_player))
        .route("/teams", get(teams))
}

pub fn me_router() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(MAX_AVATAR_BYTES);
    Router::new()
        .route("/profile", get(show).put(update))
        .route("/serial", put(change_serial))
        .route(
            "/avatar",
            get(avatar).put(upload).delete(remove).layer(limit),
        )
}

async fn countries() -> ApiResponse<&'static [&'static str]> {
    ApiResponse::new(COUNTRIES)
}

/// Members need team names to fill the favourite-team selects; the admin patch API needs
/// `patches.manage`, so this read-only list only requires a session.
async fn teams(
    _user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<Vec<TeamPick>>, AppError> {
    Ok(ApiResponse::new(service::list_teams(&state.pool).await?))
}

async fn public_player(
    _user: CurrentUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<PublicProfile>, AppError> {
    let id =
        i32::try_from(parse_id(&id)?).map_err(|_| AppError::NotFound("player not found".into()))?;
    Ok(ApiResponse::new(
        service::public_profile(&state.pool, id).await?,
    ))
}

async fn show(
    user: CurrentUser,
    State(state): State<AppState>,
) -> Result<ApiResponse<OwnerProfile>, AppError> {
    Ok(ApiResponse::new(
        service::owner_profile(&state.pool, user.id).await?,
    ))
}

async fn update(
    user: CurrentUser,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<ProfileBody>,
) -> Result<ApiResponse<OwnerProfile>, AppError> {
    Ok(ApiResponse::new(
        service::update_profile(&state.pool, user.id, body).await?,
    ))
}

async fn change_serial(
    user: CurrentUser,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<SerialBody>,
) -> Result<ApiResponse<OwnerProfile>, AppError> {
    Ok(ApiResponse::new(
        serial::change_serial(&state.pool, &state.login_limiter, user.id, body).await?,
    ))
}

fn etag_header(etag: &str) -> Result<HeaderValue, AppError> {
    HeaderValue::from_str(&format!("\"{etag}\""))
        .map_err(|_| AppError::Internal("invalid stored avatar etag".into()))
}

/// Private + no-cache: the browser may keep the image but must revalidate with the ETag.
fn cache_headers(etag: HeaderValue) -> [(header::HeaderName, HeaderValue); 2] {
    [
        (header::ETAG, etag),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        ),
    ]
}

async fn avatar(
    user: CurrentUser,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let img = service::avatar(&state.pool, user.id).await?;
    let etag = etag_header(&img.etag)?;
    let hit = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| if_none_match_hits(v, &img.etag));
    if hit {
        return Ok((StatusCode::NOT_MODIFIED, cache_headers(etag)).into_response());
    }
    let mime = HeaderValue::from_str(&img.mime)
        .map_err(|_| AppError::Internal("invalid stored avatar mime".into()))?;
    let hardening = [
        (header::CONTENT_TYPE, mime),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
        (
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static("inline; filename=\"avatar\""),
        ),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; sandbox"),
        ),
    ];
    Ok((cache_headers(etag), hardening, img.data).into_response())
}

/// Content-Type is only a gate against cross-site forms; the image type comes from the bytes.
fn read_avatar(
    headers: &HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Bytes, AppError> {
    let allowed = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(|m| m.trim().to_ascii_lowercase())
        .is_some_and(|m| m == "application/octet-stream" || m.starts_with("image/"));
    if !allowed {
        return Err(AppError::UnsupportedMediaType(
            "Content-Type must be application/octet-stream or image/*".into(),
        ));
    }
    body.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => AppError::PayloadTooLarge("avatar exceeds 512 KB".into()),
        _ => AppError::BadRequest("could not read the request body".into()),
    })
}

async fn upload(
    user: CurrentUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<ApiResponse<AvatarState>, AppError> {
    let bytes = read_avatar(&headers, body)?;
    Ok(ApiResponse::new(
        service::upload_avatar(&state.pool, user.id, &bytes).await?,
    ))
}

async fn remove(user: CurrentUser, State(state): State<AppState>) -> Result<StatusCode, AppError> {
    service::delete_avatar(&state.pool, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
