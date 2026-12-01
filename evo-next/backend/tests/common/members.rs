//! Helpers for member-management tests: raw legacy rows, the Sixserver login query, shortcuts.
use axum::http::StatusCode;
use axum::Router;
use evo_next::routes::build_router;
use serde_json::Value;
use sqlx::MySqlPool;

use super::{build_state, register_player, send, unique_name, Reply};

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// Registered through the API (so hash6 is real), then forced to the pending state.
pub async fn make_pending(app: &Router, pool: &MySqlPool) -> (i32, String, String) {
    let name = unique_name();
    let (id, cookie) = register_player(app, pool, &name).await;
    sqlx::query("UPDATE weblm_players SET approved = 'no' WHERE player_id = ?")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    (id, name, cookie)
}

pub async fn make_active(app: &Router, pool: &MySqlPool) -> (i32, String, String) {
    let name = unique_name();
    let (id, cookie) = register_player(app, pool, &name).await;
    (id, name, cookie)
}

pub async fn insert_status(
    pool: &MySqlPool,
    id: i32,
    name: &str,
    kind: &str,
    active: &str,
    expire: i64,
    reason: &str,
) -> i64 {
    let res = sqlx::query(
        "INSERT INTO weblm_playerstatus (userId, userName, `type`, `active`, `date`, expireDate, reason) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(name)
    .bind(kind)
    .bind(active)
    .bind(now() - 100)
    .bind(expire)
    .bind(reason)
    .execute(pool)
    .await
    .unwrap();
    res.last_insert_id() as i64
}

/// (approved, rejected, rejectReason) straight from weblm_players.
pub async fn player_state(pool: &MySqlPool, id: i32) -> (String, i64, String) {
    sqlx::query_as(
        "SELECT COALESCE(approved, ''), CAST(rejected AS SIGNED), rejectReason \
         FROM weblm_players WHERE player_id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn status_rows(pool: &MySqlPool, id: i32, kind: &str, active: &str) -> i64 {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_playerstatus \
         WHERE userId = ? AND `type` = ? AND `active` = ?",
    )
    .bind(id)
    .bind(kind)
    .bind(active)
    .fetch_one(pool)
    .await
    .unwrap();
    n
}

pub async fn hash6_of(pool: &MySqlPool, id: i32) -> String {
    let (h,): (String,) = sqlx::query_as("SELECT hash6 FROM weblm_players WHERE player_id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
    h
}

/// Verbatim Sixserver/lib/fiveserver/data6.py findByHash: Some(player_id) when the game server
/// would let this hash6 in.
pub async fn sixserver_login(pool: &MySqlPool, hash6: &str) -> Option<i32> {
    let row: Option<(i32, String, String, String)> = sqlx::query_as(
        "SELECT player_id,name,serial6,hash6 FROM weblm_players WHERE approved=\"yes\" AND hash6 = ?",
    )
    .bind(hash6)
    .fetch_optional(pool)
    .await
    .unwrap();
    row.map(|r| r.0)
}

pub async fn session_count(pool: &MySqlPool, id: i32) -> i64 {
    let (n,): (i64,) =
        sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_sessions WHERE player_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
    n
}

pub async fn audit_for(
    pool: &MySqlPool,
    action: &str,
    target: i32,
) -> Vec<(Option<i32>, Option<String>)> {
    sqlx::query_as(
        "SELECT actor_id, details FROM evo_audit_log WHERE action = ? AND target_player_id = ? ORDER BY id",
    )
    .bind(action)
    .bind(target)
    .fetch_all(pool)
    .await
    .unwrap()
}

pub async fn post(app: &Router, uri: &str, body: Option<Value>, cookie: &str) -> Reply {
    send(app, "POST", uri, body, Some(cookie)).await
}

pub async fn get(app: &Router, uri: &str, cookie: &str) -> Reply {
    send(app, "GET", uri, None, Some(cookie)).await
}

pub fn detail(r: &Reply) -> String {
    r.body["detail"].as_str().unwrap_or_default().to_string()
}

pub async fn names_in(app: &Router, cookie: &str, query: &str) -> Vec<String> {
    let r = get(app, &format!("/api/admin/members?{query}"), cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect()
}

pub async fn reg(app: &axum::Router, pool: &sqlx::MySqlPool, name: &str) -> (i32, String) {
    register_player(app, pool, name).await
}

pub async fn setup() -> Option<(MySqlPool, Router)> {
    let (pool, state) = build_state(true, false).await?;
    Some((pool, build_router(state)))
}

pub fn url(id: i32, action: &str) -> String {
    format!("/api/admin/members/{id}/{action}")
}
