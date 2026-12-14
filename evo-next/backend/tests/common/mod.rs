//! Shared integration-test helpers. Gated: every entry point returns None (and the test passes
//! trivially) unless TEST_DATABASE_URL points at a disposable MySQL loaded with setup/dbinit.sql.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use evo_next::config::Config;
use evo_next::state::AppState;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::MySqlPool;
use tower::ServiceExt;

pub mod access;
pub mod emblems;
pub mod formats;
pub mod lobbies;
pub mod members;
pub mod patches;
pub mod profiles;
pub mod seed;
pub mod setup_env;
pub mod sixgame;
pub mod tourney;

pub const SERIAL: &str = "ABCD-EFGH-IJKL-MNOP-QRST";

pub async fn build_state(auto_approve: bool, secure: bool) -> Option<(MySqlPool, AppState)> {
    build_state_with(auto_approve, secure, &[]).await
}

/// `extra` adds raw env pairs (e.g. the Sixserver admin vars) to the test config.
pub async fn build_state_with(
    auto_approve: bool,
    secure: bool,
    extra: &[(&str, String)],
) -> Option<(MySqlPool, AppState)> {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipped: TEST_DATABASE_URL unset");
        return None;
    };
    Some(build_state_at(&url, auto_approve, secure, extra).await)
}

/// Same as `build_state_with` against an explicit database URL (isolated wizard schemas).
pub async fn build_state_at(
    url: &str,
    auto_approve: bool,
    secure: bool,
    extra: &[(&str, String)],
) -> (MySqlPool, AppState) {
    let url = url.to_string();
    let pool = evo_next::db::connect(&url).await.unwrap();
    evo_next::db::migrate(&pool).await.unwrap();
    let (u, a, s) = (url.clone(), auto_approve.to_string(), secure.to_string());
    let extra: Vec<(String, String)> = extra
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let config = Config::from_lookup(move |k| match k {
        "DATABASE_URL" => Some(u.clone()),
        "STATIC_DIR" => Some("/nonexistent".into()),
        "AUTO_APPROVE" => Some(a.clone()),
        "COOKIE_SECURE" => Some(s.clone()),
        other => extra
            .iter()
            .find(|(n, _)| n == other)
            .map(|(_, v)| v.clone()),
    })
    .unwrap();
    let state = AppState::new(pool.clone(), config);
    (pool, state)
}

pub fn unique_name() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("t{}", n % 1_000_000_000_000_000)
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: header::HeaderMap,
    pub body: Value,
}

impl Reply {
    pub fn set_cookie(&self) -> Option<String> {
        self.headers
            .get(header::SET_COOKIE)
            .map(|v| v.to_str().unwrap().to_string())
    }
    /// `name=value` pair usable as a request Cookie header.
    pub fn cookie_pair(&self) -> String {
        self.set_cookie()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }
}

pub async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> Reply {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let req = match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string())),
        None => b.body(Body::empty()),
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply {
        status,
        headers,
        body,
    }
}

/// Raw-body request (uploads): no JSON assumptions, caller picks the Content-Type.
pub async fn send_raw(
    app: &Router,
    method: &str,
    uri: &str,
    body: Vec<u8>,
    content_type: &str,
    cookie: Option<&str>,
) -> Reply {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let res = app
        .clone()
        .oneshot(b.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply {
        status,
        headers,
        body,
    }
}

/// Registers an auto-approved account through the real API and returns (player_id, cookie).
pub async fn register_player(app: &Router, pool: &MySqlPool, name: &str) -> (i32, String) {
    let body = json!({"name": name, "password": "correct-horse-1", "serial": SERIAL});
    let r = send(app, "POST", "/api/auth/register", Some(body), None).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let (id,): (i32,) = sqlx::query_as("SELECT player_id FROM weblm_players WHERE name = ?")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap();
    (id, r.cookie_pair())
}
