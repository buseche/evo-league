//! A successful server restart leaves an audit entry; a refused one does not.

mod common;

use axum::http::StatusCode;
use common::access::audit_count;
use common::lobbies::stub_sixserver;
use common::tourney::ctx_with;
use serde_json::json;

#[tokio::test]
async fn successful_restart_is_audited_with_actor_and_no_target() {
    let stub = stub_sixserver(200).await;
    let extra = vec![
        ("SIXSERVER_ADMIN_URL", stub.url.clone()),
        ("SIXSERVER_ADMIN_USER", "admin".into()),
        ("SIXSERVER_ADMIN_PASSWORD", "yourpassword".into()),
    ];
    let Some(c) = ctx_with(&extra).await else {
        return;
    };
    let me = c.admin_req("GET", "/api/auth/me", None).await;
    let actor = me.body["data"]["id"].as_i64().unwrap() as i32;
    let r = c
        .admin_req(
            "POST",
            "/api/admin/server/restart",
            Some(json!({"confirm": true})),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    assert_eq!(audit_count(&c.pool, "server.restart", actor).await, 1);
    let (t, d): (Option<i32>, Option<String>) = sqlx::query_as(
        "SELECT target_player_id, details FROM evo_audit_log WHERE action = 'server.restart' AND actor_id = ?",
    )
    .bind(actor)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert!(t.is_none() && d.is_none());
}
