//! GET /api/server/status. Gated by TEST_DATABASE_URL (see common). six_stats is a shared
//! single-row table, so every mutating case lives in one test and restores the row at the end.

mod common;

use axum::http::StatusCode;
use axum::Router;
use common::{build_state, register_player, send, unique_name};
use evo_next::routes::build_router;
use serde_json::json;
use sqlx::MySqlPool;

async fn setup() -> Option<(MySqlPool, Router)> {
    let (pool, state) = build_state(true, false).await?;
    Some((pool, build_router(state)))
}

async fn fetch(app: &Router, cookie: &str) -> serde_json::Value {
    let r = send(app, "GET", "/api/server/status", None, Some(cookie)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["ok"], true);
    r.body["data"].clone()
}

#[tokio::test]
async fn requires_a_session() {
    let Some((_, app)) = setup().await else {
        return;
    };
    let r = send(&app, "GET", "/api/server/status", None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.body["status"], 401);
}

#[tokio::test]
async fn reflects_six_stats_and_defaults_when_empty() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = register_player(&app, &pool, &unique_name()).await;

    sqlx::query("DELETE FROM six_stats")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        fetch(&app, &cookie).await,
        json!({"onlineUsers": 0, "maintenance": false, "season": 1})
    );

    sqlx::query(
        "INSERT INTO six_stats (onlineUsers, maintenance, season, debugMode) VALUES (17, 0, 3, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        fetch(&app, &cookie).await,
        json!({"onlineUsers": 17, "maintenance": false, "season": 3})
    );

    sqlx::query("UPDATE six_stats SET onlineUsers = 5, maintenance = 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        fetch(&app, &cookie).await,
        json!({"onlineUsers": 5, "maintenance": true, "season": 3})
    );

    sqlx::query("UPDATE six_stats SET onlineUsers = -4, maintenance = 0")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(fetch(&app, &cookie).await["onlineUsers"], 0);

    sqlx::query("UPDATE six_stats SET onlineUsers = 0, maintenance = 0, season = 1")
        .execute(&pool)
        .await
        .unwrap();
}
