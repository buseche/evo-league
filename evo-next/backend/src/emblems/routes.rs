//! Admin import/delete (PatchesManage) and the public emblem image. `Perm<..>` is the first
//! extractor so 401/403 win over body validation.
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::Router;

use super::input::{validate_items, ConfirmBody};
use super::service;
use super::views::{ImportSummaryView, ProposalView};
use crate::auth::guard::{PatchesManage, Perm};
use crate::branding::input::if_none_match_hits;
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::json::ApiJson;
use crate::patches::routes::parse_index;
use crate::state::AppState;
use crate::tournaments::routes::parse_id;

pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route("/patches/{id}/emblems/proposals", get(proposals))
        .route("/patches/{id}/emblems", axum::routing::put(import))
        .route("/patches/{id}/emblems/{index}", delete(remove))
}

pub fn public_router() -> Router<AppState> {
    Router::new().route("/{id}/teams/{index}/emblem", get(image))
}

async fn proposals(
    _perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<ApiResponse<Vec<ProposalView>>, AppError> {
    let view = service::proposals(&state.pool, &state.emblems, parse_id(&id)?).await?;
    Ok(ApiResponse::new(view))
}

async fn import(
    perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<ConfirmBody>,
) -> Result<ApiResponse<ImportSummaryView>, AppError> {
    let items = validate_items(body.items)?;
    let actor = perm.auth.player_id;
    let view = service::import(&state.pool, &state.emblems, actor, parse_id(&id)?, items).await?;
    Ok(ApiResponse::new(view))
}

async fn remove(
    perm: Perm<PatchesManage>,
    State(state): State<AppState>,
    Path((id, index)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    let (id, index) = (parse_id(&id)?, parse_index(&index)?);
    service::delete(&state.pool, perm.auth.player_id, id, index).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn cache_headers(etag: HeaderValue) -> [(header::HeaderName, HeaderValue); 2] {
    [
        (header::ETAG, etag),
        // Revalidated every time: the URL carries no version, so a replaced emblem shows up at once.
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=0, must-revalidate"),
        ),
    ]
}

async fn image(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, index)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let (id, index) = (parse_id(&id)?, parse_index(&index)?);
    let meta = service::meta(&state.pool, id, index).await?;
    let etag = HeaderValue::from_str(&format!("\"{}\"", meta.etag))
        .map_err(|_| AppError::Internal("invalid stored emblem etag".into()))?;
    let hit = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| if_none_match_hits(v, &meta.etag));
    if hit {
        return Ok((StatusCode::NOT_MODIFIED, cache_headers(etag)).into_response());
    }
    let emblem = service::bytes(&state.pool, id, index, meta).await?;
    let mime = HeaderValue::from_str(&emblem.meta.content_type)
        .map_err(|_| AppError::Internal("invalid stored emblem mime".into()))?;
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
    Ok((cache_headers(etag), hardening, emblem.data).into_response())
}
