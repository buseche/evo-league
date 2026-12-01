//! Wizard state matrix, status endpoint, token verification and token log hygiene.

mod common;

use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use common::setup_env::{Iso, TOKEN};
use evo_next::auth::service::hash_password;
use serde_json::json;

async fn required(iso: &Iso) -> bool {
    evo_next::setup::state::setup_required(&iso.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn only_the_stock_admin_means_setup_is_required() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    assert!(evo_next::setup::state::default_admin_active(&iso.pool)
        .await
        .unwrap());
    assert!(!evo_next::setup::state::real_admin_exists(&iso.pool)
        .await
        .unwrap());
    assert!(required(&iso).await);
    assert_eq!(iso.marker_rows().await, 0);
    iso.cleanup().await;
}

#[tokio::test]
async fn a_real_admin_closes_the_wizard_and_writes_the_marker_lazily() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.make_admin("boss").await;
    assert!(!required(&iso).await);
    assert_eq!(iso.marker_rows().await, 1);
    assert!(!required(&iso).await);
    assert_eq!(iso.marker_rows().await, 1);
    iso.cleanup().await;
}

#[tokio::test]
async fn legacy_flag_admin_counts_and_unapproved_role_holder_does_not() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let pending = iso.insert_player("pending", "x", "no").await;
    sqlx::query("INSERT INTO evo_user_roles (player_id, role, granted_at) VALUES (?, 'admin', UTC_TIMESTAMP())")
        .bind(pending)
        .execute(&iso.pool)
        .await
        .unwrap();
    assert!(required(&iso).await);
    let legacy = iso.insert_player("legacy", "x", "yes").await;
    sqlx::query("INSERT INTO weblm_admin (player_id, admin_full, admin_ban, mod_full) VALUES (?, 'yes', 'no', 'no')")
        .bind(legacy)
        .execute(&iso.pool)
        .await
        .unwrap();
    assert!(!required(&iso).await);
    iso.cleanup().await;
}

#[tokio::test]
async fn stock_account_with_a_changed_password_is_a_real_admin() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let pwd = hash_password("my-own-secret").unwrap();
    sqlx::query("UPDATE weblm_players SET pwd = ? WHERE player_id = 1")
        .bind(pwd)
        .execute(&iso.pool)
        .await
        .unwrap();
    assert!(!evo_next::setup::state::default_admin_active(&iso.pool)
        .await
        .unwrap());
    assert!(evo_next::setup::state::real_admin_exists(&iso.pool)
        .await
        .unwrap());
    assert!(!required(&iso).await);
    iso.cleanup().await;
}

#[tokio::test]
async fn marker_alone_closes_the_wizard() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    sqlx::query("INSERT INTO evo_setup (id, completed_at) VALUES (1, UTC_TIMESTAMP())")
        .execute(&iso.pool)
        .await
        .unwrap();
    assert!(!required(&iso).await);
    iso.cleanup().await;
}

#[tokio::test]
async fn status_reports_only_the_required_flag() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let r = iso.call("GET", "/api/setup/status", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body, json!({"ok": true, "data": {"required": true}}));
    iso.make_admin("boss").await;
    let r = iso.call("GET", "/api/setup/status", None).await;
    assert_eq!(r.body, json!({"ok": true, "data": {"required": false}}));
    iso.cleanup().await;
}

#[tokio::test]
async fn verify_accepts_the_token_and_rejects_everything_else() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let v = |t: &str| json!({ "token": t });
    let r = iso
        .call("POST", "/api/setup/verify", Some(v("anything")))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "no token armed yet");
    iso.arm_token();
    let r = iso.call("POST", "/api/setup/verify", Some(v(TOKEN))).await;
    assert_eq!(
        (r.status, r.body["ok"].clone()),
        (StatusCode::OK, json!(true))
    );
    let r = iso
        .call("POST", "/api/setup/verify", Some(v("WRONG")))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.body["detail"], "invalid setup token");
    iso.make_admin("boss").await;
    let r = iso.call("POST", "/api/setup/verify", Some(v(TOKEN))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    iso.cleanup().await;
}

#[tokio::test]
async fn verify_failures_are_rate_limited_per_client_ip() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let bad = json!({"token": "nope"});
    let ip = [("x-forwarded-for", "203.0.113.9")];
    for _ in 0..10 {
        let r = iso
            .call_h("POST", "/api/setup/verify", Some(bad.clone()), &ip, None)
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let good = json!({"token": TOKEN});
    let r = iso
        .call_h("POST", "/api/setup/verify", Some(good.clone()), &ip, None)
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let other = [("x-forwarded-for", "203.0.113.10")];
    let r = iso
        .call_h("POST", "/api/setup/verify", Some(good), &other, None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    iso.cleanup().await;
}

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn token_is_logged_exactly_once_and_never_returned() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let sink = Sink::default();
    let writer = sink.clone();
    let _guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish(),
    );
    evo_next::setup::init(&iso.state).await.unwrap();
    let log = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    let token = log
        .split("SETUP TOKEN: ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .unwrap()
        .to_string();
    assert!(log.contains("/setup") && log.contains("changes on every restart"));
    let mut seen = Vec::new();
    seen.push(iso.call("GET", "/api/setup/status", None).await.body);
    seen.push(
        iso.call("POST", "/api/setup/verify", Some(json!({"token": "bad"})))
            .await
            .body,
    );
    seen.push(
        iso.call("POST", "/api/setup/verify", Some(json!({"token": token})))
            .await
            .body,
    );
    let hdr = [("x-setup-token", token.as_str())];
    let checks = iso
        .call_h("GET", "/api/setup/checks", None, &hdr, None)
        .await;
    seen.push(checks.body);
    let done = json!({"token": token, "name": "boss", "password": "pw-1"});
    let r = iso.call("POST", "/api/setup/complete", Some(done)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    seen.push(r.body);
    for body in seen {
        assert!(!body.to_string().contains(&token), "token leaked in a body");
    }
    let log = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    assert_eq!(
        log.matches(token.as_str()).count(),
        1,
        "token must be logged once"
    );
    assert!(!iso.state.setup_token.is_set());
    iso.cleanup().await;
}

#[tokio::test]
async fn init_creates_no_token_when_setup_is_not_required() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.make_admin("boss").await;
    evo_next::setup::init(&iso.state).await.unwrap();
    assert!(!iso.state.setup_token.is_set());
    iso.cleanup().await;
}

#[tokio::test]
async fn init_issues_a_fresh_token_on_every_start() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    evo_next::setup::init(&iso.state).await.unwrap();
    assert!(iso.state.setup_token.is_set());
    let first = iso.state.setup_token.matches(TOKEN);
    assert!(!first);
    iso.cleanup().await;
}
