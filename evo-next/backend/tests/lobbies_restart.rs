//! POST /api/admin/server/restart against an in-test stand-in for Sixserver's admin API.

mod common;

use axum::http::StatusCode;
use common::lobbies::{dead_url, stub_sixserver};
use common::tourney::{ctx, ctx_with};
use serde_json::json;

fn env(url: &str) -> Vec<(&'static str, String)> {
    vec![
        ("SIXSERVER_ADMIN_URL", url.to_string()),
        ("SIXSERVER_ADMIN_USER", "admin".into()),
        ("SIXSERVER_ADMIN_PASSWORD", "yourpassword".into()),
    ]
}

const RESTART: &str = "/api/admin/server/restart";

#[tokio::test]
async fn confirm_must_be_literally_true() {
    let stub = stub_sixserver(200).await;
    let Some(c) = ctx_with(&env(&stub.url)).await else {
        return;
    };
    for body in [
        json!({}),
        json!({"confirm": false}),
        json!({"confirm": "true"}),
        json!({"confirm": 1}),
    ] {
        let r = c.admin_req("POST", RESTART, Some(body.clone())).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    assert!(stub.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn not_configured_is_501_and_reported_by_the_list() {
    let Some(c) = ctx().await else { return };
    let r = c
        .admin_req("POST", RESTART, Some(json!({"confirm": true})))
        .await;
    assert_eq!(r.status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(r.body["detail"], "restart is not configured");
    assert_eq!(c.overview().await["restartConfigured"], false);
}

#[tokio::test]
async fn accepted_restart_sends_authenticated_post_and_reports_online_users() {
    let stub = stub_sixserver(200).await;
    let Some(c) = ctx_with(&env(&stub.url)).await else {
        return;
    };
    sqlx::query("DELETE FROM six_stats")
        .execute(&c.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO six_stats (onlineUsers, maintenance, season, debugMode) VALUES (7, 0, 1, 0)",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    assert_eq!(c.overview().await["restartConfigured"], true);
    let r = c
        .admin_req("POST", RESTART, Some(json!({"confirm": true})))
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(r.body["data"]["accepted"], true);
    assert_eq!(r.body["data"]["onlineUsers"], 7);
    let seen = stub.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].request_line.starts_with("POST /restart "),
        "{:?}",
        seen[0]
    );
    // base64("admin:yourpassword")
    assert_eq!(seen[0].authorization, "Basic YWRtaW46eW91cnBhc3N3b3Jk");
}

#[tokio::test]
async fn second_request_inside_the_window_is_409() {
    let stub = stub_sixserver(200).await;
    let Some(c) = ctx_with(&env(&stub.url)).await else {
        return;
    };
    let ok = c
        .admin_req("POST", RESTART, Some(json!({"confirm": true})))
        .await;
    assert_eq!(ok.status, StatusCode::ACCEPTED);
    let again = c
        .admin_req("POST", RESTART, Some(json!({"confirm": true})))
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.body["detail"], "restart already requested");
    assert_eq!(stub.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn sixserver_error_is_502_without_leaking_and_does_not_lock_the_gate() {
    let stub = stub_sixserver(500).await;
    let Some(c) = ctx_with(&env(&stub.url)).await else {
        return;
    };
    for _ in 0..2 {
        let r = c
            .admin_req("POST", RESTART, Some(json!({"confirm": true})))
            .await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY);
        assert_eq!(r.body["detail"], "game server admin API unreachable");
        assert!(!r.body.to_string().contains("yourpassword"));
    }
    assert_eq!(stub.seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn unreachable_sixserver_is_502() {
    let url = dead_url().await;
    let Some(c) = ctx_with(&env(&url)).await else {
        return;
    };
    let r = c
        .admin_req("POST", RESTART, Some(json!({"confirm": true})))
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert_eq!(r.body["detail"], "game server admin API unreachable");
}

#[tokio::test]
async fn https_against_a_plain_http_server_is_a_generic_502() {
    let stub = stub_sixserver(200).await;
    let url = stub.url.replacen("http://", "https://", 1);
    for insecure in ["false", "true"] {
        let mut vars = env(&url);
        vars.push(("SIXSERVER_ADMIN_TLS_INSECURE", insecure.into()));
        let Some(c) = ctx_with(&vars).await else {
            return;
        };
        let r = c
            .admin_req("POST", RESTART, Some(json!({"confirm": true})))
            .await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY, "insecure={insecure}");
        assert_eq!(r.body["detail"], "game server admin API unreachable");
    }
}
