//! /api/me/avatar: size cap, magic-byte sniffing, ETag and ownership.

mod common;

use axum::http::{header, StatusCode};
use common::profiles::{get_raw, gif, jpeg, png, OCTET};
use common::send;
use common::tourney::ctx;

const MAX: usize = 512 * 1024;

#[tokio::test]
async fn upload_sniffs_png_jpeg_gif_and_ignores_the_client_mime() {
    let Some(c) = ctx().await else { return };
    for (bytes, mime) in [
        (png(), "image/png"),
        (jpeg(), "image/jpeg"),
        (gif(), "image/gif"),
    ] {
        let r = c.put_avatar(&c.user, bytes.clone(), "image/webp").await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert!(r.body["data"]["avatarUrl"].is_string());
        let got = get_raw(&c.app, "/api/me/avatar", Some(&c.user), None).await;
        assert_eq!(got.status, StatusCode::OK);
        assert_eq!(got.headers[header::CONTENT_TYPE], mime);
        assert_eq!(got.bytes, bytes);
        assert_eq!(got.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(
            got.headers[header::CONTENT_DISPOSITION],
            "inline; filename=\"avatar\""
        );
        assert!(got.headers.contains_key(header::CONTENT_SECURITY_POLICY));
        assert_eq!(got.headers[header::CACHE_CONTROL], "private, no-cache");
    }
}

#[tokio::test]
async fn rejects_non_raster_empty_oversize_and_bad_content_type() {
    let Some(c) = ctx().await else { return };
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>1</script></svg>".to_vec();
    let webp = [b"RIFF".as_slice(), &[4, 0, 0, 0], b"WEBPVP8 "].concat();
    for bad in [svg, b"<html>".to_vec(), webp] {
        let r = c.put_avatar(&c.user, bad, "image/png").await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let r = c.put_avatar(&c.user, Vec::new(), OCTET).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut big = png();
    big.resize(MAX + 1, 0);
    let r = c.put_avatar(&c.user, big, OCTET).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    let mut exact = png();
    exact.resize(MAX, 0);
    assert_eq!(
        c.put_avatar(&c.user, exact, OCTET).await.status,
        StatusCode::OK
    );
    let r = c.put_avatar(&c.user, png(), "text/html").await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let r = c.put_avatar(&c.user, png(), "application/json").await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn etag_answers_304_and_changes_with_the_content() {
    let Some(c) = ctx().await else { return };
    assert_eq!(
        c.put_avatar(&c.user, png(), OCTET).await.status,
        StatusCode::OK
    );
    let first = get_raw(&c.app, "/api/me/avatar", Some(&c.user), None).await;
    let etag = first.headers[header::ETAG].to_str().unwrap().to_string();
    let hit = get_raw(&c.app, "/api/me/avatar", Some(&c.user), Some(&etag)).await;
    assert_eq!(hit.status, StatusCode::NOT_MODIFIED);
    assert!(hit.bytes.is_empty());
    assert_eq!(hit.headers[header::ETAG].to_str().unwrap(), etag);
    assert_eq!(
        c.put_avatar(&c.user, jpeg(), OCTET).await.status,
        StatusCode::OK
    );
    let after = get_raw(&c.app, "/api/me/avatar", Some(&c.user), Some(&etag)).await;
    assert_eq!(after.status, StatusCode::OK);
    assert_ne!(after.headers[header::ETAG].to_str().unwrap(), etag);
}

#[tokio::test]
async fn delete_clears_and_missing_avatar_is_404() {
    let Some(c) = ctx().await else { return };
    let (_, cookie) = c.session_player().await;
    let none = get_raw(&c.app, "/api/me/avatar", Some(&cookie), None).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    assert_eq!(
        c.put_avatar(&cookie, gif(), OCTET).await.status,
        StatusCode::OK
    );
    let r = send(&c.app, "DELETE", "/api/me/avatar", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let gone = get_raw(&c.app, "/api/me/avatar", Some(&cookie), None).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let again = send(&c.app, "DELETE", "/api/me/avatar", None, Some(&cookie)).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c.get_me(&cookie).await["avatarUrl"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn avatars_are_scoped_to_their_owner() {
    let Some(c) = ctx().await else { return };
    let (_, other) = c.session_player().await;
    assert_eq!(
        c.put_avatar(&c.user, png(), OCTET).await.status,
        StatusCode::OK
    );
    let theirs = get_raw(&c.app, "/api/me/avatar", Some(&other), None).await;
    assert_eq!(theirs.status, StatusCode::NOT_FOUND);
    let r = send(&c.app, "DELETE", "/api/me/avatar", None, Some(&other)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let mine = get_raw(&c.app, "/api/me/avatar", Some(&c.user), None).await;
    assert_eq!(mine.status, StatusCode::OK);
    let anon = get_raw(&c.app, "/api/me/avatar", None, None).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
}
