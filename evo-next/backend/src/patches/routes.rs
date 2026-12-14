//! Admin patch routes, mounted under /api/admin. `Perm<..>` is the first extractor everywhere
//! so 401/403 win over body and query validation. Uploads are raw bytes, not JSON.
use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::routing::{delete, get, post, put};
use axum::Router;

use super::import::ImportFormat;
use super::input::import_params;
use super::service;
use super::views::{PatchView, PreviewView, TeamView};
use crate::auth::guard::{PatchesManage, Perm};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::state::AppState;
use crate::tournaments::routes::parse_id;

pub const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

pub fn router() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(MAX_UPLOAD_BYTES);
    Router::new()
        .route("/patches", get(list).post(import).layer(limit))
        .route("/patches/preview", post(preview).layer(limit))
        .route("/patches/{id}", delete(remove))
        .route("/patches/{id}/teams", get(teams))
        .route("/patches/{id}/teams/{index}", put(rename))
}

/// Only application/octet-stream: it is not a CORS-safelisted type, so a cross-site HTML form
/// cannot produce this request.
fn read_upload(
    headers: &HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Bytes, AppError> {
    let is_octet = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/octet-stream"));
    if !is_octet {
        return Err(AppError::UnsupportedMediaType(
            "Content-Type must be application/octet-stream".into(),
        ));
    }
    let bytes = body.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => AppError::PayloadTooLarge("upload exceeds 5 MB".into()),
        _ => AppError::BadRequest("could not read the request body".into()),
    })?;
    if bytes.is_empty() {
        return Err(AppError::Unprocessable("the upload is empty".into()));
    }
    Ok(bytes)
}

fn format_of(q: &HashMap<String, String>) -> Result<ImportFormat, AppError> {
    ImportFormat::parse(q.get("format").map(String::as_str))
}

async fn list(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
) -> Result<ApiResponse<Vec<PatchView>>, AppError> {
    Ok(ApiResponse::new(service::list(&state.pool).await?))
}

async fn preview(
    _perm: Perm<PatchesManage>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<ApiResponse<PreviewView>, AppError> {
    let bytes = read_upload(&headers, body)?;
    Ok(ApiResponse::new(
        service::preview(format_of(&q)?, bytes).await?,
    ))
}

async fn import(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, ApiResponse<PatchView>), AppError> {
    let bytes = read_upload(&headers, body)?;
    let (format, params) = (format_of(&q)?, import_params(&q)?);
    let view = service::import(&state.pool, format, &params, bytes).await?;
    Ok((StatusCode::CREATED, ApiResponse::new(view)))
}

async fn teams(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<Vec<TeamView>>, AppError> {
    Ok(ApiResponse::new(
        service::teams(&state.pool, parse_id(&id)?).await?,
    ))
}

async fn remove(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    service::delete(&state.pool, parse_id(&id)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
struct RenameBody {
    name: String,
    abbr: Option<String>,
}

/// Team indexes start at 0, unlike row ids; unparseable ones are a 404 like missing teams.
pub fn parse_index(raw: &str) -> Result<i64, AppError> {
    raw.parse::<i64>()
        .ok()
        .filter(|v| *v >= 0)
        .ok_or_else(|| AppError::NotFound("resource not found".into()))
}

async fn rename(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path((id, index)): Path<(String, String)>,
    ApiJson(body): ApiJson<RenameBody>,
) -> Result<ApiResponse<TeamView>, AppError> {
    let (id, index) = (parse_id(&id)?, parse_index(&index)?);
    let team =
        service::rename_team(&state.pool, id, index, &body.name, body.abbr.as_deref()).await?;
    Ok(ApiResponse::new(team))
}
