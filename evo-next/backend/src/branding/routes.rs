//! Public reads (the login page needs them) and admin writes. `Perm<..>` is the first
//! extractor so 401/403 win over body validation; only the logo upload gets the 1 MB limit.
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::Router;

use super::input::{if_none_match_hits, MAX_LOGO_BYTES};
use super::service;
use super::views::BrandingView;
use crate::auth::guard::{BrandingManage, Perm};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/", get(show))
        .route("/logo", get(logo))
}

pub fn admin_router() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(MAX_LOGO_BYTES);
    Router::new()
        .route("/branding", put(rename))
        .route("/branding/logo", put(upload).delete(remove).layer(limit))
}

async fn show(State(state): State<AppState>) -> Result<ApiResponse<BrandingView>, AppError> {
    Ok(ApiResponse::new(service::get(&state.pool).await?))
}

fn etag_header(etag: &str) -> Result<HeaderValue, AppError> {
    HeaderValue::from_str(&format!("\"{etag}\""))
        .map_err(|_| AppError::Internal("invalid stored logo etag".into()))
}

fn cache_headers(etag: HeaderValue) -> [(header::HeaderName, HeaderValue); 2] {
    [
        (header::ETAG, etag),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=3600"),
        ),
    ]
}

async fn logo(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let meta = service::logo_meta(&state.pool).await?;
    let etag = etag_header(&meta.logo_etag)?;
    let hit = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| if_none_match_hits(v, &meta.logo_etag));
    if hit {
        return Ok((StatusCode::NOT_MODIFIED, cache_headers(etag)).into_response());
    }
    let logo = service::logo_bytes(&state.pool, meta).await?;
    let mime = HeaderValue::from_str(&logo.mime)
        .map_err(|_| AppError::Internal("invalid stored logo mime".into()))?;
    let hardening = [
        (header::CONTENT_TYPE, mime),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; sandbox"),
        ),
    ];
    Ok((cache_headers(etag), hardening, logo.data).into_response())
}

/// Content-Type is only a gate against cross-site forms (not CORS-safelisted values); the
/// image type itself is decided from the bytes.
fn read_logo(headers: &HeaderMap, body: Result<Bytes, BytesRejection>) -> Result<Bytes, AppError> {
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
        StatusCode::PAYLOAD_TOO_LARGE => AppError::PayloadTooLarge("logo exceeds 1 MB".into()),
        _ => AppError::BadRequest("could not read the request body".into()),
    })
}

async fn upload(
    _perm: Perm<BrandingManage>,
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<ApiResponse<BrandingView>, AppError> {
    let bytes = read_logo(&headers, body)?;
    Ok(ApiResponse::new(
        service::upload_logo(&state.pool, &bytes).await?,
    ))
}

async fn remove(
    _perm: Perm<BrandingManage>,
    State(state): State<AppState>,
) -> Result<StatusCode, AppError> {
    service::delete_logo(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenameBody {
    site_name: String,
}

async fn rename(
    _perm: Perm<BrandingManage>,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<RenameBody>,
) -> Result<ApiResponse<BrandingView>, AppError> {
    Ok(ApiResponse::new(
        service::rename(&state.pool, &body.site_name).await?,
    ))
}
