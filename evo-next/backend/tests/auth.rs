//! Auth integration tests. Gated: they run only when TEST_DATABASE_URL points at a disposable
//! MySQL already loaded with setup/dbinit.sql; otherwise each test prints a note and passes.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::routing::get;
use axum::Router;
use common::{send, unique_name, Reply, SERIAL};
use evo_next::auth::guard::{Perm, TournamentsManage};
use evo_next::routes::build_router;
use serde_json::json;
use sqlx::MySqlPool;
use tower::ServiceExt;

const PASSWORD: &str = "correct-horse-1";
// PHP: password_hash('secret123', PASSWORD_DEFAULT)
const PHP_HASH: &str = "$2y$12$85jXJvrmvXxN659SIIXBqOpLjFaq5nt1bj7McqazQ3MCjjkkmy1QC";

struct Ctx {
    pool: MySqlPool,
    app: Router,
}

async fn ctx(auto_approve: bool, secure: bool) -> Option<Ctx> {
    let (pool, state) = common::build_state(auto_approve, secure).await?;
    let admin_probe = Router::new()
        .route(
            "/admin-only",
            get(|_: Perm<TournamentsManage>| async { "ok" }),
        )
        .with_state(state.clone());
    let app = build_router(state).merge(admin_probe);
    Some(Ctx { pool, app })
}

async fn register(c: &Ctx, name: &str, password: &str) -> Reply {
    let body = json!({"name": name, "password": password, "serial": SERIAL});
    send(&c.app, "POST", "/api/auth/register", Some(body), None).await
}

async fn login(c: &Ctx, name: &str, password: &str) -> Reply {
    let body = json!({"name": name, "password": password});
    send(&c.app, "POST", "/api/auth/login", Some(body), None).await
}

#[tokio::test]
async fn short_pes6_password_registers_and_is_found_by_sixserver_query() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    // Unique per run so repeated runs against the same DB do not collide.
    let name = unique_name();
    let r = register(&c, &name, "pes2006").await;
    assert_eq!(r.status, StatusCode::CREATED);
    let expected = evo_next::auth::hash6::compute_hash6(SERIAL, &name, "pes2006").unwrap();
    let row: (i32, String, String, String) = sqlx::query_as(
        "SELECT player_id,name,serial6,hash6 FROM weblm_players WHERE approved=\"yes\" AND hash6 = ?",
    )
    .bind(&expected)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(
        (row.1.as_str(), row.3.as_str()),
        (name.as_str(), expected.as_str())
    );
    assert_eq!(login(&c, &name, "pes2006").await.status, StatusCode::OK);
}

#[tokio::test]
async fn change_password_accepts_short_new_password() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    let s = login(&c, &name, PASSWORD).await.cookie_pair();
    let body = json!({"currentPassword": PASSWORD, "newPassword": "pes2006"});
    let r = send(
        &c.app,
        "POST",
        "/api/auth/change-password",
        Some(body),
        Some(&s),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(login(&c, &name, "pes2006").await.status, StatusCode::OK);
}

#[tokio::test]
async fn register_is_visible_to_sixserver_login_query() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    let r = register(&c, &name, PASSWORD).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.body["data"]["name"], name.as_str());
    assert_eq!(r.body["data"]["approved"], true);
    assert!(r.set_cookie().is_some(), "approved registration logs in");

    let expected = evo_next::auth::hash6::compute_hash6(SERIAL, &name, PASSWORD).unwrap();
    // Verbatim query from Sixserver/lib/fiveserver/data6.py findByHash.
    let row: (i32, String, String, String) = sqlx::query_as(
        "SELECT player_id,name,serial6,hash6 FROM weblm_players WHERE approved=\"yes\" AND hash6 = ?",
    )
    .bind(&expected)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(row.1, name);
    assert_eq!(row.2, "ABCDEFGHIJKLMNOPQRST");
    assert_eq!(row.3, expected);

    let (pwd, ip, versions): (Vec<u8>, String, String) = sqlx::query_as(
        "SELECT pwd, COALESCE(ip,''), versions FROM weblm_players WHERE player_id = ?",
    )
    .bind(row.0)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert!(pwd.starts_with(b"$2y$10$") && pwd.len() == 60);
    assert_eq!((ip.as_str(), versions.as_str()), ("", "H"));
}

#[tokio::test]
async fn rust_bcrypt_hash_verifies_in_php() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    if std::process::Command::new("php")
        .arg("-v")
        .output()
        .is_err()
    {
        eprintln!("skipped: php not installed");
        return;
    }
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    let (pwd,): (Vec<u8>,) = sqlx::query_as("SELECT pwd FROM weblm_players WHERE name = ?")
        .bind(&name)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    let out = std::process::Command::new("php")
        .args([
            "-r",
            "echo password_verify(getenv('P'), getenv('H')) ? 'OK' : 'NO';",
        ])
        .env("P", PASSWORD)
        .env("H", String::from_utf8(pwd).unwrap())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "OK");
}

#[tokio::test]
async fn legacy_php_bcrypt_row_can_log_in() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    sqlx::query("INSERT INTO weblm_players (name, pwd, approved) VALUES (?, ?, 'yes')")
        .bind(&name)
        .bind(PHP_HASH.as_bytes())
        .execute(&c.pool)
        .await
        .unwrap();
    let ok = login(&c, &name, "secret123").await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["data"]["name"], name.as_str());
    assert_eq!(ok.body["data"]["isAdmin"], false);
    // Name lookup follows the legacy case-insensitive collation.
    assert_eq!(
        login(&c, &name.to_uppercase(), "secret123").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn bad_credentials_are_indistinguishable() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    let wrong = login(&c, &name, "wrong-password").await;
    let unknown = login(&c, "no_such_user_xyz", "wrong-password").await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.body, unknown.body);
    assert_eq!(wrong.body["detail"], "invalid credentials");
}

#[tokio::test]
async fn pending_account_gets_403_until_approved() {
    let Some(c) = ctx(false, true).await else {
        return;
    };
    let name = unique_name();
    let r = register(&c, &name, PASSWORD).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.body["data"]["approved"], false);
    assert!(r.set_cookie().is_none(), "no auto-login when pending");

    let pending = login(&c, &name, PASSWORD).await;
    assert_eq!(pending.status, StatusCode::FORBIDDEN);
    assert_eq!(pending.body["detail"], "account pending approval");

    sqlx::query("UPDATE weblm_players SET approved='yes' WHERE name = ?")
        .bind(&name)
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(login(&c, &name, PASSWORD).await.status, StatusCode::OK);
}

#[tokio::test]
async fn banned_account_gets_403() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    let id = register(&c, &name, PASSWORD).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    sqlx::query("INSERT INTO weblm_playerstatus (userId, userName, `type`, `active`, expireDate) VALUES (?, ?, 'B', 'Y', 0)")
        .bind(id)
        .bind(&name)
        .execute(&c.pool)
        .await
        .unwrap();
    let r = login(&c, &name, PASSWORD).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["detail"], "account is banned");
}

#[tokio::test]
async fn session_cookie_flags_and_me() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    let r = login(&c, &name, PASSWORD).await;
    let cookie = r.set_cookie().unwrap();
    for part in [
        "evo_session=",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=604800",
        "Secure",
    ] {
        assert!(cookie.contains(part), "{cookie} missing {part}");
    }
    let me = send(&c.app, "GET", "/api/auth/me", None, Some(&r.cookie_pair())).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["data"]["name"], name.as_str());
    assert_eq!(me.body["data"]["isAdmin"], false);

    let anon = send(&c.app, "GET", "/api/auth/me", None, None).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        anon.headers[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let forged = send(
        &c.app,
        "GET",
        "/api/auth/me",
        None,
        Some("evo_session=nope"),
    )
    .await;
    assert_eq!(forged.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn insecure_cookie_when_configured() {
    let Some(c) = ctx(true, false).await else {
        return;
    };
    let name = unique_name();
    let cookie = register(&c, &name, PASSWORD).await.set_cookie().unwrap();
    assert!(!cookie.contains("Secure"));
}

#[tokio::test]
async fn expired_session_is_401_and_row_removed() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    let r = register(&c, &name, PASSWORD).await;
    let pair = r.cookie_pair();
    sqlx::query("UPDATE evo_sessions SET expires_at = NOW() - INTERVAL 1 HOUR WHERE player_id = ?")
        .bind(r.body["data"]["id"].as_i64().unwrap())
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(
        send(&c.app, "GET", "/api/auth/me", None, Some(&pair))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let (left,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evo_sessions WHERE token_hash = ?")
        .bind(evo_next::auth::session::hash_token(
            pair.split_once('=').unwrap().1,
        ))
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn admin_guard_403_then_200() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    let r = register(&c, &name, PASSWORD).await;
    let pair = r.cookie_pair();
    let id = r.body["data"]["id"].as_i64().unwrap();
    assert_eq!(
        send(&c.app, "GET", "/admin-only", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(&c.app, "GET", "/admin-only", None, Some(&pair))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("INSERT INTO weblm_admin (player_id, admin_full) VALUES (?, 'yes')")
        .bind(id)
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(
        send(&c.app, "GET", "/admin-only", None, Some(&pair))
            .await
            .status,
        StatusCode::OK
    );
    let me = send(&c.app, "GET", "/api/auth/me", None, Some(&pair)).await;
    assert_eq!(me.body["data"]["isAdmin"], true);
}

#[tokio::test]
async fn change_password_updates_hash6_and_revokes_other_sessions() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    let s1 = login(&c, &name, PASSWORD).await.cookie_pair();
    let s2 = login(&c, &name, PASSWORD).await.cookie_pair();
    let change = |cur: &str| json!({"currentPassword": cur, "newPassword": "brand-new-pass-2"});

    let bad = send(
        &c.app,
        "POST",
        "/api/auth/change-password",
        Some(change("nope-nope-1")),
        Some(&s1),
    )
    .await;
    assert_eq!(bad.status, StatusCode::FORBIDDEN);

    let ok = send(
        &c.app,
        "POST",
        "/api/auth/change-password",
        Some(change(PASSWORD)),
        Some(&s1),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);

    let want = evo_next::auth::hash6::compute_hash6(SERIAL, &name, "brand-new-pass-2").unwrap();
    let (h6,): (String,) = sqlx::query_as("SELECT hash6 FROM weblm_players WHERE name = ?")
        .bind(&name)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(h6, want);
    assert_eq!(
        send(&c.app, "GET", "/api/auth/me", None, Some(&s1))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        send(&c.app, "GET", "/api/auth/me", None, Some(&s2))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&c, &name, PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&c, &name, "brand-new-pass-2").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn duplicate_registration_is_409_case_insensitive() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    assert_eq!(
        register(&c, &name, PASSWORD).await.status,
        StatusCode::CREATED
    );
    let dup = register(&c, &name.to_uppercase(), PASSWORD).await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(
        dup.headers[header::CONTENT_TYPE],
        "application/problem+json"
    );
}

#[tokio::test]
async fn validation_and_content_type_errors() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let bad = [
        json!({"name": "bad name", "password": PASSWORD, "serial": SERIAL}),
        json!({"name": unique_name(), "password": "", "serial": SERIAL}),
        json!({"name": unique_name(), "password": PASSWORD, "serial": "123"}),
        json!({"name": unique_name(), "password": PASSWORD, "serial": SERIAL, "email": "nope"}),
        json!({"name": unique_name()}),
    ];
    for body in bad {
        let r = send(&c.app, "POST", "/api/auth/register", Some(body), None).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("name=a&password=b"))
        .unwrap();
    let res = c.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn logout_deletes_session_and_clears_cookie() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    let pair = register(&c, &name, PASSWORD).await.cookie_pair();
    let out = send(&c.app, "POST", "/api/auth/logout", None, Some(&pair)).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.set_cookie().unwrap().contains("Max-Age=0"));
    assert_eq!(
        send(&c.app, "GET", "/api/auth/me", None, Some(&pair))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn repeated_failures_trigger_429() {
    let Some(c) = ctx(true, true).await else {
        return;
    };
    let name = unique_name();
    register(&c, &name, PASSWORD).await;
    for _ in 0..10 {
        assert_eq!(
            login(&c, &name, "wrong-password-x").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        login(&c, &name, PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}
