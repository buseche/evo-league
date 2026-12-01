//! Rejected uploads: every case must be a 422 and leave no patch behind (gated by
//! TEST_DATABASE_URL).

mod common;

use axum::http::StatusCode;
use common::patches::{synthetic_of, teams_json};
use common::tourney::ctx;
use common::unique_name;
use serde_json::json;

#[tokio::test]
async fn invalid_inputs_are_422() {
    let Some(c) = ctx().await else { return };
    let ok = teams_json(&[(1, "A")]);
    let name = unique_name();
    let dup = json!({"teams": [{"index": 1, "name": "A"}, {"index": 1, "name": "B"}]}).to_string();
    let orphan = json!({"teams": [{"index": 1, "name": "A"}],
        "players": [{"index": 1, "name": "P", "teamIndex": 99}]})
    .to_string();
    let mut corrupt = synthetic_of(false);
    corrupt[700_000] ^= 0xFF;
    let long = "x".repeat(101);
    let cases: Vec<(String, Vec<u8>, &str)> = vec![
        (format!("format=json&name={name}"), vec![], "empty body"),
        (
            format!("format=json&name={name}&sixPatchHash=zz"),
            ok.clone(),
            "bad hash",
        ),
        (format!("format=xml&name={name}"), ok.clone(), "bad format"),
        (format!("name={name}"), ok.clone(), "missing format"),
        (format!("format=json&name={long}"), ok.clone(), "long name"),
        (
            "format=json&name=%20%20".to_string(),
            ok.clone(),
            "blank name",
        ),
        ("format=json".to_string(), ok.clone(), "missing name"),
        (
            format!("format=json&name={name}"),
            dup.into_bytes(),
            "duplicate indexes",
        ),
        (
            format!("format=json&name={name}"),
            orphan.into_bytes(),
            "unknown player team",
        ),
        (
            format!("format=of&name={name}"),
            b"short".to_vec(),
            "wrong size",
        ),
        (format!("format=of&name={name}"), corrupt, "checksum"),
        (
            format!("format=csv&name={name}"),
            b"a,b\n1,2\n".to_vec(),
            "csv header",
        ),
    ];
    for (query, body, label) in cases {
        let r = c
            .upload("POST", &format!("/api/admin/patches?{query}"), body)
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{label}: {:?}",
            r.body
        );
    }
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evo_patches WHERE name = ?")
        .bind(&name)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn option_file_errors_do_not_leak_internals() {
    let Some(c) = ctx().await else { return };
    let r = c.import("of", &unique_name(), b"short".to_vec()).await;
    let detail = r.body["detail"].as_str().unwrap();
    assert!(detail.contains("expected"));
    assert!(!detail.contains("sqlx") && !detail.contains("panicked"));
}

#[tokio::test]
async fn preview_validates_without_name() {
    let Some(c) = ctx().await else { return };
    let r = c
        .upload(
            "POST",
            "/api/admin/patches/preview?format=json",
            b"{".to_vec(),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = c
        .upload("POST", "/api/admin/patches/preview?format=json", vec![])
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}
