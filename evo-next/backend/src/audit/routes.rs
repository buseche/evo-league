//! GET /api/admin/audit: newest first, keyset by id.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::Router;
use serde::Serialize;

use crate::access::input::parse_page;
use crate::auth::guard::{Perm, RolesManage};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::players::service::slice_page;
use crate::state::AppState;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 100;

pub fn router() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

#[derive(Debug, sqlx::FromRow)]
struct AuditRow {
    id: i64,
    actor_id: Option<i32>,
    actor_name: Option<String>,
    action: String,
    target_id: Option<i32>,
    target_name: Option<String>,
    details: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditItem {
    id: i64,
    actor_id: Option<i32>,
    actor_name: Option<String>,
    action: String,
    target_id: Option<i32>,
    target_name: Option<String>,
    details: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditPage {
    items: Vec<AuditItem>,
    next_cursor: Option<i64>,
}

impl From<AuditRow> for AuditItem {
    fn from(r: AuditRow) -> Self {
        Self {
            id: r.id,
            actor_id: r.actor_id,
            actor_name: r.actor_name,
            action: r.action,
            target_id: r.target_id,
            target_name: r.target_name,
            details: r.details,
            created_at: r.created_at,
        }
    }
}

const SELECT: &str = "\
    SELECT CAST(l.id AS SIGNED) AS id, l.actor_id AS actor_id, a.name AS actor_name, \
    l.action AS action, l.target_player_id AS target_id, t.name AS target_name, \
    l.details AS details, DATE_FORMAT(l.created_at, '%Y-%m-%dT%H:%i:%sZ') AS created_at \
    FROM evo_audit_log l \
    LEFT JOIN weblm_players a ON a.player_id = l.actor_id \
    LEFT JOIN weblm_players t ON t.player_id = l.target_player_id \
    WHERE (? IS NULL OR l.id < ?) ORDER BY l.id DESC LIMIT ?";

// Raw string query: malformed params are 422 here, not axum's typed-Query 400.
async fn list(
    _perm: Perm<RolesManage>,
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<ApiResponse<AuditPage>, AppError> {
    let (cursor, limit) = parse_page(
        q.get("cursor").map(String::as_str),
        q.get("limit").map(String::as_str),
        DEFAULT_LIMIT,
        MAX_LIMIT,
    )?;
    let rows: Vec<AuditRow> = sqlx::query_as(SELECT)
        .bind(cursor)
        .bind(cursor)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    let (rows, next_cursor) = slice_page(rows, limit, |r| r.id);
    Ok(ApiResponse::new(AuditPage {
        items: rows.into_iter().map(Into::into).collect(),
        next_cursor,
    }))
}
