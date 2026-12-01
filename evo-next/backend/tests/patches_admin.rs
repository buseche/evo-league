//! Guard, routing conventions, list and delete of /api/admin/patches (gated by TEST_DATABASE_URL).

mod common;

use axum::http::{header, StatusCode};
use common::tourney::ctx;
use common::{send, send_raw};
use serde_json::json;

#[tokio::test]
async fn patch_routes_require_login_and_admin_role() {
    let Some(c) = ctx().await else { return };
    let (id, _) = c.new_patch(&[(1, "A")]).await;
    let routes = [
        ("GET", "/api/admin/patches".to_string()),
        ("POST", "/api/admin/patches?format=json&name=x".to_string()),
        ("POST", "/api/admin/patches/preview?format=json".to_string()),
        ("GET", format!("/api/admin/patches/{id}/teams")),
        ("DELETE", format!("/api/admin/patches/{id}")),
        ("PUT", format!("/api/admin/patches/{id}/teams/1")),
    ];
    for (method, uri) in routes {
        let anon = send(&c.app, method, &uri, Some(json!({})), None).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        // Invalid body and query must not mask the 403.
        let ct = "application/octet-stream";
        let user = send_raw(&c.app, method, &uri, Vec::new(), ct, Some(&c.user)).await;
        assert_eq!(user.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
    assert_eq!(c.patch_teams(id).await.status, StatusCode::OK);
}

#[tokio::test]
async fn non_numeric_and_missing_ids_are_404_problem_json() {
    let Some(c) = ctx().await else { return };
    for (method, uri) in [
        ("GET", "/api/admin/patches/abc/teams"),
        ("DELETE", "/api/admin/patches/abc"),
        ("GET", "/api/admin/patches/0/teams"),
        ("GET", "/api/admin/patches/999999999/teams"),
        ("DELETE", "/api/admin/patches/999999999"),
    ] {
        let r = c.admin_req(method, uri, None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{method} {uri}");
        let ct = r.headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .to_string();
        assert_eq!(ct, "application/problem+json");
    }
}

#[tokio::test]
async fn list_is_newest_first_with_counts() {
    let Some(c) = ctx().await else { return };
    let (first, _) = c.new_patch(&[(1, "A")]).await;
    let (second, name) = c.new_patch(&[(1, "A"), (2, "B")]).await;
    let r = c.admin_req("GET", "/api/admin/patches", None).await;
    assert_eq!(r.status, StatusCode::OK);
    let rows = r.body["data"].as_array().unwrap();
    let pos = |id: i64| rows.iter().position(|p| p["id"] == id).unwrap();
    assert!(pos(second) < pos(first));
    let mine = &rows[pos(second)];
    assert_eq!(mine["name"], name);
    assert_eq!(mine["teamCount"], 2);
    assert_eq!(mine["playerCount"], 0);
    assert_eq!(mine["sixPatchHash"], json!(null));
    let at = mine["importedAt"].as_str().unwrap();
    assert!(at.ends_with('Z') && at.len() == 20, "{at}");
}

#[tokio::test]
async fn delete_removes_patch_and_children() {
    let Some(c) = ctx().await else { return };
    let (id, _) = c.new_patch(&[(1, "A"), (2, "B")]).await;
    let r = c
        .admin_req("DELETE", &format!("/api/admin/patches/{id}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(c.patch_teams(id).await.status, StatusCode::NOT_FOUND);
    let (left,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evo_patch_teams WHERE patch_id = ?")
        .bind(id)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn upload_content_type_and_size_limits() {
    let Some(c) = ctx().await else { return };
    let uri = "/api/admin/patches/preview?format=json";
    let body = common::patches::teams_json(&[(1, "A")]);
    let r = send_raw(
        &c.app,
        "POST",
        uri,
        body.clone(),
        "application/json",
        Some(&c.admin),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let r = send_raw(&c.app, "POST", uri, body, "text/plain", Some(&c.admin)).await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let big = vec![b' '; 6 * 1024 * 1024];
    let r = c
        .upload("POST", "/api/admin/patches?format=json&name=big", big)
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.body["status"], 413);
    let ct = r.headers[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .to_string();
    assert_eq!(ct, "application/problem+json");
    let big = vec![b' '; 6 * 1024 * 1024];
    let r = c.upload("POST", uri, big).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
}
