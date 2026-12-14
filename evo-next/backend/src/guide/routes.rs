//! Public guide reads and admin writes. `Perm<..>` is the first extractor so 401/403 win over
//! body validation; only the image upload gets the 2 MB limit.
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;

use super::input::MAX_IMAGE_BYTES;
use super::service;
use super::views::{GuideView, ImageView};
use crate::auth::guard::{GuideManage, Perm};
use crate::branding::input::if_none_match_hits;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/", get(show))
        .route("/images/{id}", get(image))
}

pub fn admin_router() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(MAX_IMAGE_BYTES);
    Router::new()
        .route("/guide", put(save))
        .route("/guide/images", post(upload).layer(limit))
}

async fn show(State(state): State<AppState>) -> Result<ApiResponse<GuideView>, AppError> {
    Ok(ApiResponse::new(service::get(&state.pool).await?))
}

fn cache_headers(etag: HeaderValue) -> [(header::HeaderName, HeaderValue); 2] {
    [
        (header::ETAG, etag),
        (header::CACHE_CONTROL, HeaderValue::from_static(IMMUTABLE)),
    ]
}

async fn image(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let meta = service::image_meta(&state.pool, id).await?;
    let etag = HeaderValue::from_str(&format!("\"{}\"", meta.etag))
        .map_err(|_| AppError::Internal("invalid stored image etag".into()))?;
    let hit = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| if_none_match_hits(v, &meta.etag));
    if hit {
        return Ok((StatusCode::NOT_MODIFIED, cache_headers(etag)).into_response());
    }
    let img = service::image_bytes(&state.pool, id, meta).await?;
    let mime = HeaderValue::from_str(&img.mime)
        .map_err(|_| AppError::Internal("invalid stored image mime".into()))?;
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
    Ok((cache_headers(etag), hardening, img.data).into_response())
}

/// Content-Type is only a gate against cross-site forms; the image type is decided from bytes.
fn read_image(headers: &HeaderMap, body: Result<Bytes, BytesRejection>) -> Result<Bytes, AppError> {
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
        StatusCode::PAYLOAD_TOO_LARGE => AppError::PayloadTooLarge("image exceeds 2 MB".into()),
        _ => AppError::BadRequest("could not read the request body".into()),
    })
}

async fn upload(
    _perm: Perm<GuideManage>,
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<ApiResponse<ImageView>, AppError> {
    let bytes = read_image(&headers, body)?;
    Ok(ApiResponse::new(
        service::upload_image(&state.pool, &bytes).await?,
    ))
}

#[derive(serde::Deserialize)]
struct SaveBody {
    title: String,
    body: String,
}

async fn save(
    _perm: Perm<GuideManage>,
    State(state): State<AppState>,
    ApiJson(body): ApiJson<SaveBody>,
) -> Result<ApiResponse<GuideView>, AppError> {
    Ok(ApiResponse::new(
        service::save(&state.pool, &body.title, &body.body).await?,
    ))
}
