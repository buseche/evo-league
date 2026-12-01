//! GET /api/setup/checks: token gating and each check's reachable ok/warn/fail path.

mod common;

use axum::http::StatusCode;
use common::setup_env::{Iso, TOKEN};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const HDR: [(&str, &str); 1] = [("x-setup-token", TOKEN)];

async fn checks(iso: &Iso, extra: &[(&str, &str)]) -> Value {
    let mut h = HDR.to_vec();
    h.extend_from_slice(extra);
    let r = iso.call_h("GET", "/api/setup/checks", None, &h, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"].clone()
}

fn find<'a>(data: &'a Value, key: &str) -> &'a Value {
    data["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .unwrap_or_else(|| panic!("missing check {key}"))
}

fn status(data: &Value, key: &str) -> String {
    find(data, key)["status"].as_str().unwrap().to_string()
}

/// Minimal HTTP server answering every request with the given status line.
async fn fake_admin(status_line: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                return;
            };
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let resp =
                format!("HTTP/1.1 {status_line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    format!("http://{addr}")
}

fn admin_env(url: &str, password: &str) -> Vec<(&'static str, String)> {
    vec![
        ("SIXSERVER_ADMIN_URL", url.to_string()),
        ("SIXSERVER_ADMIN_USER", "admin".to_string()),
        ("SIXSERVER_ADMIN_PASSWORD", password.to_string()),
    ]
}

#[tokio::test]
async fn token_header_is_required_and_checked() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let r = iso.call("GET", "/api/setup/checks", None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = iso
        .call_h(
            "GET",
            "/api/setup/checks",
            None,
            &[("x-setup-token", "BAD")],
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    iso.make_admin("boss").await;
    let r = iso
        .call_h("GET", "/api/setup/checks", None, &HDR, None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    iso.cleanup().await;
}

#[tokio::test]
async fn fresh_install_lists_every_check_and_can_continue() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    let keys: Vec<&str> = d["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "database",
            "schema",
            "migrations",
            "sixserver_stats",
            "sixserver_running",
            "sixserver_admin",
            "sixserver_admin_password",
            "default_admin",
            "cookies"
        ]
    );
    assert_eq!(d["canContinue"], true);
    for c in d["checks"].as_array().unwrap() {
        assert!(c["label"].as_str().is_some_and(|l| !l.is_empty()));
        assert!(c["detail"].as_str().is_some_and(|l| !l.is_empty()));
    }
    let (v,): (String,) = sqlx::query_as("SELECT VERSION()")
        .fetch_one(&iso.pool)
        .await
        .unwrap();
    let want = if v.starts_with("5.7.") { "ok" } else { "warn" };
    assert_eq!(status(&d, "database"), want);
    assert_eq!(status(&d, "schema"), "ok");
    assert_eq!(status(&d, "migrations"), "ok");
    assert!(find(&d, "migrations")["detail"]
        .as_str()
        .unwrap()
        .ends_with("tablas evo_ presentes"));
    assert_eq!(status(&d, "default_admin"), "warn");
    iso.cleanup().await;
}

#[tokio::test]
async fn missing_legacy_table_fails_schema_and_blocks_continue() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    sqlx::query("DROP TABLE six_profiles")
        .execute(&iso.pool)
        .await
        .unwrap();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "schema"), "fail");
    let detail = find(&d, "schema")["detail"].as_str().unwrap();
    assert!(detail.contains("six_profiles") && !detail.contains("weblm_players"));
    assert_eq!(d["canContinue"], false);
    iso.cleanup().await;
}

#[tokio::test]
async fn missing_evo_setup_fails_migrations() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    sqlx::query("DROP TABLE evo_setup")
        .execute(&iso.pool)
        .await
        .unwrap();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "migrations"), "fail");
    assert_eq!(d["canContinue"], false);
    iso.cleanup().await;
}

#[tokio::test]
async fn sixserver_stats_and_running_follow_their_tables() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_stats"), "warn");
    assert_eq!(status(&d, "sixserver_running"), "warn");
    assert!(find(&d, "sixserver_running")["detail"]
        .as_str()
        .unwrap()
        .contains("todavia no ha reportado sus lobbies"));
    sqlx::query("INSERT INTO six_stats (maintenance) VALUES (0)")
        .execute(&iso.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO evo_lobbies_active (position, name, lobby_type, show_matches, check_roster_hash, source, started_at) VALUES (0, 'Main', 'open', 1, 1, 'db', UTC_TIMESTAMP())")
        .execute(&iso.pool).await.unwrap();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_stats"), "ok");
    assert_eq!(status(&d, "sixserver_running"), "ok");
    iso.cleanup().await;
}

#[tokio::test]
async fn unconfigured_admin_client_warns_and_password_check_does_not_apply() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_admin"), "warn");
    assert_eq!(
        find(&d, "sixserver_admin")["detail"],
        "reinicio desde el panel no configurado"
    );
    assert_eq!(status(&d, "sixserver_admin_password"), "ok");
    iso.cleanup().await;
}

#[tokio::test]
async fn configured_admin_is_probed_without_leaking_credentials() {
    let url = fake_admin("200 OK").await;
    let env = admin_env(&url, "changeme");
    let extra: Vec<(&str, String)> = env.iter().map(|(k, v)| (*k, v.clone())).collect();
    let Some(iso) = Iso::create_with(false, &extra).await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_admin"), "ok");
    assert_eq!(status(&d, "sixserver_admin_password"), "warn");
    let all = d.to_string();
    assert!(!all.contains("changeme") && !all.contains(&url) && !all.contains("127.0.0.1"));
    iso.cleanup().await;
}

#[tokio::test]
async fn rejected_credentials_and_dead_port_warn() {
    let url = fake_admin("401 Unauthorized").await;
    let env = admin_env(&url, "a-long-enough-password");
    let extra: Vec<(&str, String)> = env.iter().map(|(k, v)| (*k, v.clone())).collect();
    let Some(iso) = Iso::create_with(false, &extra).await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_admin"), "warn");
    assert!(find(&d, "sixserver_admin")["detail"]
        .as_str()
        .unwrap()
        .contains("credenciales"));
    assert_eq!(status(&d, "sixserver_admin_password"), "ok");
    iso.cleanup().await;

    let env = admin_env("http://127.0.0.1:1", "a-long-enough-password");
    let extra: Vec<(&str, String)> = env.iter().map(|(k, v)| (*k, v.clone())).collect();
    let Some(iso) = Iso::create_with(false, &extra).await else {
        return;
    };
    iso.arm_token();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "sixserver_admin"), "warn");
    assert!(find(&d, "sixserver_admin")["detail"]
        .as_str()
        .unwrap()
        .contains("no responde"));
    iso.cleanup().await;
}

#[tokio::test]
async fn default_admin_is_ok_once_the_stock_account_is_off() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    sqlx::query("UPDATE weblm_players SET approved = 'no' WHERE player_id = 1")
        .execute(&iso.pool)
        .await
        .unwrap();
    let d = checks(&iso, &[]).await;
    assert_eq!(status(&d, "default_admin"), "ok");
    iso.cleanup().await;
}

#[tokio::test]
async fn cookie_check_compares_policy_with_forwarded_scheme() {
    let Some(plain) = Iso::create_with(false, &[]).await else {
        return;
    };
    plain.arm_token();
    assert_eq!(status(&checks(&plain, &[]).await, "cookies"), "ok");
    let d = checks(&plain, &[("x-forwarded-proto", "https")]).await;
    assert_eq!(status(&d, "cookies"), "warn");
    plain.cleanup().await;

    let Some(secure) = Iso::create_with(true, &[]).await else {
        return;
    };
    secure.arm_token();
    assert_eq!(status(&checks(&secure, &[]).await, "cookies"), "warn");
    let d = checks(&secure, &[("x-forwarded-proto", "https")]).await;
    assert_eq!(status(&d, "cookies"), "ok");
    secure.cleanup().await;
}
