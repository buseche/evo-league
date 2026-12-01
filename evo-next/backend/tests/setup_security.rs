//! Security panel for existing deployments: /api/admin/security.

mod common;

use axum::http::StatusCode;
use common::setup_env::Iso;
use serde_json::json;

const GET: &str = "/api/admin/security";
const DISABLE: &str = "/api/admin/security/disable-default-admin";

#[tokio::test]
async fn overview_reports_the_stock_account_and_the_admin_password() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let (_, cookie) = iso.make_admin("boss").await;
    let r = iso.call_h("GET", GET, None, &[], Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.body["data"],
        json!({"defaultAdminActive": true, "sixserverAdminPasswordDefault": false})
    );
    iso.cleanup().await;

    let env = [
        ("SIXSERVER_ADMIN_URL", "http://127.0.0.1:1".to_string()),
        ("SIXSERVER_ADMIN_USER", "admin".to_string()),
        ("SIXSERVER_ADMIN_PASSWORD", "yourpassword".to_string()),
    ];
    let Some(iso) = Iso::create_with(false, &env).await else {
        return;
    };
    let (_, cookie) = iso.make_admin("boss").await;
    let r = iso.call_h("GET", GET, None, &[], Some(&cookie)).await;
    assert_eq!(r.body["data"]["sixserverAdminPasswordDefault"], true);
    assert!(!r.body.to_string().contains("yourpassword"));
    iso.cleanup().await;
}

#[tokio::test]
async fn disabling_the_stock_account_works_once() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let (id, cookie) = iso.make_admin("boss").await;
    let stock = iso.login("Admin", "changeme").await.cookie_pair();
    let r = iso.call_h("POST", DISABLE, None, &[], Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"], json!({"defaultAdminActive": false}));
    assert_eq!(
        iso.login("Admin", "changeme").await.status,
        StatusCode::FORBIDDEN
    );
    let old = iso
        .call_h("GET", "/api/auth/me", None, &[], Some(&stock))
        .await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
    let r = iso.call_h("GET", GET, None, &[], Some(&cookie)).await;
    assert_eq!(r.body["data"]["defaultAdminActive"], false);
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM evo_audit_log \
         WHERE action = 'security.default_admin_disabled' AND actor_id = ? AND target_player_id = 1",
    )
    .bind(id).fetch_one(&iso.pool).await.unwrap();
    assert_eq!(n, 1);
    let again = iso.call_h("POST", DISABLE, None, &[], Some(&cookie)).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    iso.cleanup().await;
}

#[tokio::test]
async fn it_never_locks_the_site_out() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    let stock = iso.login("Admin", "changeme").await.cookie_pair();
    let r = iso.call_h("POST", DISABLE, None, &[], Some(&stock)).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["detail"], "no other administrator");
    assert_eq!(iso.login("Admin", "changeme").await.status, StatusCode::OK);
    iso.cleanup().await;
}

#[tokio::test]
async fn routes_require_roles_manage() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    for (m, u) in [("GET", GET), ("POST", DISABLE)] {
        let r = iso.call(m, u, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{u}");
    }
    iso.insert_player("plain", "pw-plain", "yes").await;
    let cookie = iso.login("plain", "pw-plain").await.cookie_pair();
    for (m, u) in [("GET", GET), ("POST", DISABLE)] {
        let r = iso.call_h(m, u, None, &[], Some(&cookie)).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{u}");
    }
    iso.cleanup().await;
}
