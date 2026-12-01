//! Branding endpoints (gated by TEST_DATABASE_URL). One shared row, so every test that mutates it
//! starts by clearing it and the file runs with --test-threads=1 like the rest of the suite.

mod common;

use axum::http::{header, StatusCode};
use common::tourney::{ctx, Ctx};
use common::{send, send_raw, Reply};
use serde_json::json;

const OCTET: &str = "application/octet-stream";

fn png() -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(b"fake-body-1");
    b
}

fn jpeg() -> Vec<u8> {
    vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]
}

fn gif() -> Vec<u8> {
    b"GIF89a\x01\x00\x01\x00".to_vec()
}

fn webp() -> Vec<u8> {
    [b"RIFF".as_slice(), &[4, 0, 0, 0], b"WEBPVP8 "].concat()
}

impl Ctx {
    async fn put_logo(&self, body: Vec<u8>, ct: &str) -> Reply {
        let uri = "/api/admin/branding/logo";
        send_raw(&self.app, "PUT", uri, body, ct, Some(&self.admin)).await
    }
    async fn reset_branding(&self) {
        let r = self
            .admin_req("DELETE", "/api/admin/branding/logo", None)
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
        let r = self
            .admin_req(
                "PUT",
                "/api/admin/branding",
                Some(json!({"siteName": "evo-League"})),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK);
    }
}

async fn get_logo_raw(
    c: &Ctx,
    if_none_match: Option<&str>,
) -> (StatusCode, header::HeaderMap, Vec<u8>) {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut b = Request::builder().uri("/api/branding/logo");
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
async fn public_get_works_without_auth_and_has_defaults() {
    let Some(c) = ctx().await else { return };
    c.reset_branding().await;
    let r = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["ok"], true);
    assert_eq!(
        r.body["data"],
        json!({"siteName": "evo-League", "hasLogo": false, "logoVersion": null})
    );
    let (status, headers, _) = get_logo_raw(&c, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
}

#[tokio::test]
async fn admin_routes_require_login_and_admin_role() {
    let Some(c) = ctx().await else { return };
    let routes = [
        ("PUT", "/api/admin/branding/logo"),
        ("DELETE", "/api/admin/branding/logo"),
        ("PUT", "/api/admin/branding"),
    ];
    for (method, uri) in routes {
        let anon = send_raw(&c.app, method, uri, png(), OCTET, None).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let user = send_raw(&c.app, method, uri, png(), OCTET, Some(&c.user)).await;
        assert_eq!(user.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
    c.reset_branding().await;
    let r = send_raw(
        &c.app,
        "PUT",
        "/api/admin/branding/logo",
        png(),
        OCTET,
        Some(&c.user),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let meta = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(meta.body["data"]["hasLogo"], false);
}

#[tokio::test]
async fn accepts_png_jpeg_gif_webp_with_detected_mime() {
    let Some(c) = ctx().await else { return };
    let cases = [
        (png(), "image/png", OCTET),
        (jpeg(), "image/jpeg", "image/jpeg"),
        (gif(), "image/gif", OCTET),
        (webp(), "image/webp", "image/png"),
    ];
    for (bytes, mime, ct) in cases {
        let r = c.put_logo(bytes.clone(), ct).await;
        assert_eq!(r.status, StatusCode::OK, "{mime}: {:?}", r.body);
        assert_eq!(r.body["data"]["hasLogo"], true);
        let (status, headers, body) = get_logo_raw(&c, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CONTENT_TYPE], mime);
        assert_eq!(body, bytes);
    }
}

#[tokio::test]
async fn rejects_non_images_by_magic_bytes_even_with_image_header() {
    let Some(c) = ctx().await else { return };
    c.reset_branding().await;
    let bad: [(&[u8], &str); 5] = [
        (
            b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>",
            "image/svg+xml",
        ),
        (b"<html><script>alert(1)</script></html>", "image/png"),
        (b"just text", OCTET),
        (b"", OCTET),
        (b"RIFF\x04\x00\x00\x00WAVEfmt ", "image/webp"),
    ];
    for (bytes, ct) in bad {
        let r = c.put_logo(bytes.to_vec(), ct).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{ct} {bytes:?}");
        assert_eq!(r.headers[header::CONTENT_TYPE], "application/problem+json");
    }
    let wrong_ct = c.put_logo(png(), "text/html").await;
    assert_eq!(wrong_ct.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let meta = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(meta.body["data"]["hasLogo"], false);
}

#[tokio::test]
async fn enforces_one_megabyte_limit() {
    let Some(c) = ctx().await else { return };
    c.reset_branding().await;
    let mut big = png();
    big.resize(1024 * 1024 + 1, 0);
    let r = c.put_logo(big, OCTET).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/problem+json");
    let mut exact = png();
    exact.resize(1024 * 1024, 7);
    let ok = c.put_logo(exact.clone(), OCTET).await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    let (_, _, body) = get_logo_raw(&c, None).await;
    assert_eq!(body, exact);
}

#[tokio::test]
async fn logo_has_security_and_cache_headers_and_honors_etag() {
    let Some(c) = ctx().await else { return };
    let up = c.put_logo(png(), OCTET).await;
    let version = up.body["data"]["logoVersion"].as_str().unwrap().to_string();
    assert_eq!(version.len(), 16);
    let (status, h, _) = get_logo_raw(&c, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h[header::ETAG], format!("\"{version}\""));
    assert_eq!(h[header::CACHE_CONTROL], "public, max-age=3600");
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(
        h[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'; sandbox"
    );
    let (status, h, body) = get_logo_raw(&c, Some(&format!("\"{version}\""))).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());
    assert_eq!(h[header::ETAG], format!("\"{version}\""));
    let (status, _, _) = get_logo_raw(&c, Some("\"other\"")).await;
    assert_eq!(status, StatusCode::OK);
    let meta = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(meta.body["data"]["logoVersion"], version);
}

#[tokio::test]
async fn delete_is_idempotent_and_removes_the_logo() {
    let Some(c) = ctx().await else { return };
    c.put_logo(png(), OCTET).await;
    for _ in 0..2 {
        let r = c
            .admin_req("DELETE", "/api/admin/branding/logo", None)
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }
    let (status, _, _) = get_logo_raw(&c, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let meta = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(meta.body["data"]["hasLogo"], false);
    assert_eq!(meta.body["data"]["logoVersion"], json!(null));
}

#[tokio::test]
async fn site_name_update_and_validation() {
    let Some(c) = ctx().await else { return };
    c.reset_branding().await;
    let r = c
        .admin_req(
            "PUT",
            "/api/admin/branding",
            Some(json!({"siteName": "  Liga Pro  "})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["data"]["siteName"], "Liga Pro");
    let pub_ = send(&c.app, "GET", "/api/branding", None, None).await;
    assert_eq!(pub_.body["data"]["siteName"], "Liga Pro");
    for bad in ["", "   ", &"x".repeat(41), "a\nb", "a\u{7}b"] {
        let r = c
            .admin_req("PUT", "/api/admin/branding", Some(json!({"siteName": bad})))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
    }
    let r = c
        .admin_req("PUT", "/api/admin/branding", Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    c.reset_branding().await;
}
