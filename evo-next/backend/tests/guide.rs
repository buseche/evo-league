//! Guide endpoints (gated by TEST_DATABASE_URL). One shared row, so the file runs with
//! --test-threads=1 like the rest of the suite.

mod common;

use axum::http::{header, StatusCode};
use common::tourney::{ctx, Ctx};
use common::{send, send_raw};
use serde_json::json;

const OCTET: &str = "application/octet-stream";

fn png(tag: &str) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(tag.as_bytes());
    b
}

async fn get_image_raw(
    c: &Ctx,
    uri: &str,
    if_none_match: Option<&str>,
) -> (StatusCode, header::HeaderMap, Vec<u8>) {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut b = Request::builder().uri(uri);
    if let Some(v) = if_none_match {
        b = b.header(header::IF_NONE_MATCH, v);
    }
    let res = c
        .app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, headers, bytes)
}

#[tokio::test]
async fn public_get_works_without_auth() {
    let Some(c) = ctx().await else { return };
    let r = send(&c.app, "GET", "/api/guide", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["ok"], true);
    assert!(r.body["data"]["title"].is_string());
    assert!(r.body["data"]["body"].is_string());
    assert!(r.body["data"].get("updatedAt").is_some());
}

#[tokio::test]
async fn admin_routes_require_login_and_admin_role() {
    let Some(c) = ctx().await else { return };
    let put_body = json!({"title": "T", "body": "B"});
    let anon = send(
        &c.app,
        "PUT",
        "/api/admin/guide",
        Some(put_body.clone()),
        None,
    )
    .await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    let user = c.user_req("PUT", "/api/admin/guide", Some(put_body)).await;
    assert_eq!(user.status, StatusCode::FORBIDDEN);
    let uri = "/api/admin/guide/images";
    let anon = send_raw(&c.app, "POST", uri, png("a"), OCTET, None).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    let user = send_raw(&c.app, "POST", uri, png("a"), OCTET, Some(&c.user)).await;
    assert_eq!(user.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn save_trims_title_and_round_trips_body() {
    let Some(c) = ctx().await else { return };
    let body = "# Hola\n\n- uno\n- ñandú\n\tcode";
    let r = c
        .admin_req(
            "PUT",
            "/api/admin/guide",
            Some(json!({"title": "  Como jugar  ", "body": body})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["title"], "Como jugar");
    assert_eq!(r.body["data"]["body"], body);
    assert!(r.body["data"]["updatedAt"].is_string());
    let g = send(&c.app, "GET", "/api/guide", None, None).await;
    assert_eq!(g.body["data"], r.body["data"]);
}

#[tokio::test]
async fn save_validates_title_and_body() {
    let Some(c) = ctx().await else { return };
    let long_title = "x".repeat(81);
    let long_body = "x".repeat(100_001);
    let bad = [
        json!({"title": "", "body": ""}),
        json!({"title": "   ", "body": ""}),
        json!({"title": long_title, "body": ""}),
        json!({"title": "a\nb", "body": ""}),
        json!({"title": "ok", "body": long_body}),
        json!({"body": "x"}),
    ];
    for b in bad {
        let r = c
            .admin_req("PUT", "/api/admin/guide", Some(b.clone()))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", b);
    }
    let max = "y".repeat(100_000);
    let ok = c
        .admin_req(
            "PUT",
            "/api/admin/guide",
            Some(json!({"title": "Como jugar", "body": max})),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    c.admin_req(
        "PUT",
        "/api/admin/guide",
        Some(json!({"title": "Como jugar", "body": ""})),
    )
    .await;
}

#[tokio::test]
async fn image_upload_and_serve_with_headers_and_304() {
    let Some(c) = ctx().await else { return };
    let bytes = png("guide-image-1");
    let uri = "/api/admin/guide/images";
    let r = send_raw(&c.app, "POST", uri, bytes.clone(), OCTET, Some(&c.admin)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let id = r.body["data"]["id"].as_u64().unwrap();
    let url = r.body["data"]["url"].as_str().unwrap().to_string();
    assert_eq!(url, format!("/api/guide/images/{id}"));
    let (status, h, body) = get_image_raw(&c, &url, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, bytes);
    assert_eq!(h[header::CONTENT_TYPE], "image/png");
    assert_eq!(
        h[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        h[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'; sandbox"
    );
    let etag = h[header::ETAG].to_str().unwrap().to_string();
    let (status, _, body) = get_image_raw(&c, &url, Some(&etag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());
    let (status, _, _) = get_image_raw(&c, &url, Some("\"other\"")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn image_upload_accepts_image_content_type() {
    let Some(c) = ctx().await else { return };
    let uri = "/api/admin/guide/images";
    let r = send_raw(&c.app, "POST", uri, png("ct"), "image/png", Some(&c.admin)).await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn image_upload_rejects_bad_input() {
    let Some(c) = ctx().await else { return };
    let uri = "/api/admin/guide/images";
    let bad: [(&[u8], &str); 3] = [
        (
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            "image/svg+xml",
        ),
        (b"just text", OCTET),
        (b"", OCTET),
    ];
    for (bytes, ct) in bad {
        let r = send_raw(&c.app, "POST", uri, bytes.to_vec(), ct, Some(&c.admin)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{ct} {bytes:?}");
    }
    let r = send_raw(&c.app, "POST", uri, png("x"), "text/html", Some(&c.admin)).await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn image_upload_enforces_two_megabyte_limit() {
    let Some(c) = ctx().await else { return };
    let uri = "/api/admin/guide/images";
    let mut big = png("big");
    big.resize(2 * 1024 * 1024 + 1, 0);
    let r = send_raw(&c.app, "POST", uri, big, OCTET, Some(&c.admin)).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    let mut exact = png("exact");
    exact.resize(2 * 1024 * 1024, 7);
    let ok = send_raw(&c.app, "POST", uri, exact, OCTET, Some(&c.admin)).await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
}

#[tokio::test]
async fn missing_image_is_404() {
    let Some(c) = ctx().await else { return };
    let (status, h, _) = get_image_raw(&c, "/api/guide/images/999999999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(h[header::CONTENT_TYPE], "application/problem+json");
}
