//! Fixtures for the profile endpoints: image bytes, raw GETs and a plain session per player.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::tourney::Ctx;
use super::{register_player, send, send_raw, unique_name, Reply};

pub const OCTET: &str = "application/octet-stream";

pub fn png() -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(b"avatar-body-1");
    b
}

pub fn jpeg() -> Vec<u8> {
    vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]
}

pub fn gif() -> Vec<u8> {
    b"GIF89a\x01\x00\x01\x00".to_vec()
}

pub struct Raw {
    pub status: StatusCode,
    pub headers: header::HeaderMap,
    pub bytes: Vec<u8>,
}

pub async fn get_raw(app: &Router, uri: &str, cookie: Option<&str>, inm: Option<&str>) -> Raw {
    let mut b = Request::builder().uri(uri);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    if let Some(v) = inm {
        b = b.header(header::IF_NONE_MATCH, v);
    }
    let res = app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    Raw {
        status,
        headers,
        bytes,
    }
}

impl Ctx {
    /// A second approved player with a real session (id, cookie).
    pub async fn session_player(&self) -> (i32, String) {
        register_player(&self.app, &self.pool, &unique_name()).await
    }

    pub async fn put_avatar(&self, cookie: &str, body: Vec<u8>, ct: &str) -> Reply {
        send_raw(&self.app, "PUT", "/api/me/avatar", body, ct, Some(cookie)).await
    }

    pub async fn put_profile(&self, cookie: &str, body: Value) -> Reply {
        send(
            &self.app,
            "PUT",
            "/api/me/profile",
            Some(body),
            Some(cookie),
        )
        .await
    }

    pub async fn get_me(&self, cookie: &str) -> Value {
        let r = send(&self.app, "GET", "/api/me/profile", None, Some(cookie)).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["data"].clone()
    }

    /// Read as the shared member session, which is never the owner of a freshly seeded player.
    pub async fn public_player(&self, id: i32) -> Reply {
        let uri = format!("/api/players/{id}");
        send(&self.app, "GET", &uri, None, Some(&self.user)).await
    }

    pub async fn public_player_as(&self, cookie: &str, id: i32) -> Reply {
        let uri = format!("/api/players/{id}");
        send(&self.app, "GET", &uri, None, Some(cookie)).await
    }
}

pub fn keys(v: &Value) -> Vec<String> {
    let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
    k.sort();
    k
}

pub fn sorted(items: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = items.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

pub fn full_profile_body() -> Value {
    json!({"alias": "Zizou", "message": "hola", "nationality": "Spain", "country": "France"})
}
