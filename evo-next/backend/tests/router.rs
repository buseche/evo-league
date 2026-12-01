use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use evo_next::config::Config;
use evo_next::routes::build_router;
use evo_next::state::AppState;
use http_body_util::BodyExt;
use sqlx::mysql::MySqlPoolOptions;
use tower::ServiceExt;

fn config(static_dir: &std::path::Path, db_url: &str) -> Config {
    let dir = static_dir.to_string_lossy().to_string();
    let url = db_url.to_string();
    Config::from_lookup(move |k| match k {
        "DATABASE_URL" => Some(url.clone()),
        "STATIC_DIR" => Some(dir.clone()),
        _ => None,
    })
    .unwrap()
}

/// Lazy pool: no connection is attempted until a query runs, so routing tests need no DB.
fn lazy_app(static_dir: &std::path::Path) -> axum::Router {
    let url = "mysql://u:p@127.0.0.1:1/none";
    let pool = MySqlPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_lazy(url)
        .unwrap();
    build_router(AppState {
        pool,
        config: Arc::new(config(static_dir, url)),
    })
}

async fn body_string(res: axum::response::Response) -> String {
    String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

#[tokio::test]
async fn unknown_api_path_is_404_problem_json() {
    let dir = tempfile::tempdir().unwrap();
    let res = lazy_app(dir.path())
        .oneshot(get("/api/nope"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        res.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let v: serde_json::Value = serde_json::from_str(&body_string(res).await).unwrap();
    assert_eq!(v["status"], 404);
}

#[tokio::test]
async fn spa_fallback_serves_index_html() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), "<html>spa</html>").unwrap();
    std::fs::write(dir.path().join("app.js"), "console.log(1)").unwrap();
    let app = lazy_app(dir.path());

    let res = app.clone().oneshot(get("/players/42")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_string(res).await, "<html>spa</html>");

    let res = app.oneshot(get("/app.js")).await.unwrap();
    assert_eq!(body_string(res).await, "console.log(1)");
}

#[tokio::test]
async fn health_is_503_problem_when_db_down() {
    let dir = tempfile::tempdir().unwrap();
    let res = lazy_app(dir.path())
        .oneshot(get("/api/health"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        res.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
}

/// Gated: runs only when TEST_DATABASE_URL points at a disposable MySQL.
#[tokio::test]
async fn health_ok_and_migration_applies_with_real_db() {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipped: TEST_DATABASE_URL unset");
        return;
    };
    let pool = evo_next::db::connect(&url).await.unwrap();
    evo_next::db::migrate(&pool).await.unwrap();
    evo_next::db::migrate(&pool).await.unwrap(); // idempotent

    sqlx::query("SELECT token_hash, player_id, created_at, expires_at FROM evo_sessions LIMIT 1")
        .fetch_optional(&pool)
        .await
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let app = build_router(AppState {
        pool,
        config: Arc::new(config(dir.path(), &url)),
    });
    let res = app.oneshot(get("/api/health")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body_string(res).await).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"ok": true, "data": {"status": "ok", "db": true}})
    );
}
