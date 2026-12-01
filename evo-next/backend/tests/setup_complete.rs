//! POST /api/setup/complete: effects, stock-account neutralization, conflicts and validation.

mod common;

use axum::http::StatusCode;
use common::setup_env::{Iso, TOKEN};
use common::SERIAL;
use serde_json::{json, Value};

fn body(name: &str, password: &str, serial: Option<&str>) -> Value {
    let mut b = json!({"token": TOKEN, "name": name, "password": password});
    if let Some(s) = serial {
        b["serial"] = json!(s);
    }
    b
}

async fn complete(iso: &Iso, b: Value) -> common::Reply {
    iso.call("POST", "/api/setup/complete", Some(b)).await
}

async fn hashes(iso: &Iso, name: &str) -> (String, String) {
    sqlx::query_as("SELECT serial6, hash6 FROM weblm_players WHERE name = ?")
        .bind(name)
        .fetch_one(&iso.pool)
        .await
        .unwrap()
}

async fn player_count(iso: &Iso) -> i64 {
    let (n,): (i64,) = sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_players")
        .fetch_one(&iso.pool)
        .await
        .unwrap();
    n
}

#[tokio::test]
async fn happy_path_creates_a_logged_in_super_admin_and_retires_the_stock_account() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let stock = iso.login("Admin", "changeme").await;
    assert_eq!(stock.status, StatusCode::OK);
    let stock_cookie = stock.cookie_pair();

    let r = complete(&iso, body("Boss", "s3cret-pass", Some(SERIAL))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(d["name"], "Boss");
    assert_eq!(d["roles"], json!(["admin"]));
    assert_eq!(d["permissions"].as_array().unwrap().len(), 8);
    let id = d["id"].as_i64().unwrap() as i32;
    let cookie = r.cookie_pair();
    let me = iso
        .call_h("GET", "/api/auth/me", None, &[], Some(&cookie))
        .await;
    assert_eq!(me.status, StatusCode::OK);

    let login = iso.login("Boss", "s3cret-pass").await;
    assert_eq!(login.status, StatusCode::OK);
    assert_eq!(
        login.body["data"]["permissions"].as_array().unwrap().len(),
        8
    );
    let old = iso.login("Admin", "changeme").await;
    assert_eq!(old.status, StatusCode::FORBIDDEN);
    assert!(old.body["detail"]
        .as_str()
        .unwrap()
        .contains("Cuenta por defecto desactivada"));
    let old_me = iso
        .call_h("GET", "/api/auth/me", None, &[], Some(&stock_cookie))
        .await;
    assert_eq!(old_me.status, StatusCode::UNAUTHORIZED);

    assert_eq!(iso.marker_rows().await, 1);
    let (by,): (Option<i32>,) = sqlx::query_as("SELECT completed_by FROM evo_setup WHERE id = 1")
        .fetch_one(&iso.pool)
        .await
        .unwrap();
    assert_eq!(by, Some(id));
    assert!(!iso.state.setup_token.is_set());
    let again = complete(&iso, body("Other", "pw", None)).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    let (granted_by,): (Option<i32>,) = sqlx::query_as(
        "SELECT granted_by FROM evo_user_roles WHERE player_id = ? AND role = 'admin'",
    )
    .bind(id)
    .fetch_one(&iso.pool)
    .await
    .unwrap();
    assert_eq!(granted_by, None);
    assert_eq!(iso.audit_count("setup.complete").await, 1);
    assert_eq!(iso.audit_count("setup.default_admin_disabled").await, 1);
    let (actor,): (Option<i32>,) =
        sqlx::query_as("SELECT actor_id FROM evo_audit_log WHERE action = 'setup.complete'")
            .fetch_one(&iso.pool)
            .await
            .unwrap();
    assert_eq!(actor, Some(id));
    iso.cleanup().await;
}

#[tokio::test]
async fn serial_gives_a_hash6_the_game_login_query_finds() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let r = complete(&iso, body("Boss", "s3cret-pass", Some(SERIAL))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let want = evo_next::auth::hash6::compute_hash6(SERIAL, "Boss", "s3cret-pass").unwrap();
    let (serial6, hash6) = hashes(&iso, "Boss").await;
    assert_eq!(
        (serial6.as_str(), hash6.as_str()),
        (SERIAL.replace('-', "").as_str(), want.as_str())
    );
    let found: Option<(String,)> =
        sqlx::query_as("SELECT name FROM weblm_players WHERE approved=\"yes\" AND hash6 = ?")
            .bind(&want)
            .fetch_optional(&iso.pool)
            .await
            .unwrap();
    assert_eq!(found.unwrap().0, "Boss");
    iso.cleanup().await;
}

#[tokio::test]
async fn without_a_serial_the_legacy_empty_defaults_are_stored() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let r = complete(&iso, body("Boss", "x", None)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(hashes(&iso, "Boss").await, (String::new(), String::new()));
    assert_eq!(iso.login("Boss", "x").await.status, StatusCode::OK);
    iso.cleanup().await;
}

#[tokio::test]
async fn names_clashing_with_the_stock_account_are_rejected_in_any_case() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    for name in ["Admin", "admin", "ADMIN", "aDmIn"] {
        let r = complete(&iso, body(name, "pw", None)).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{name}");
    }
    assert_eq!((iso.marker_rows().await, player_count(&iso).await), (0, 1));
    assert!(iso.state.setup_token.is_set());
    iso.cleanup().await;
}

#[tokio::test]
async fn duplicate_hash6_is_a_conflict() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let h = evo_next::auth::hash6::compute_hash6(SERIAL, "Boss", "pw").unwrap();
    let id = iso.insert_player("someone", "pw", "yes").await;
    sqlx::query("UPDATE weblm_players SET hash6 = ? WHERE player_id = ?")
        .bind(h)
        .bind(id)
        .execute(&iso.pool)
        .await
        .unwrap();
    let r = complete(&iso, body("Boss", "pw", Some(SERIAL))).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(iso.marker_rows().await, 0);
    iso.cleanup().await;
}

#[tokio::test]
async fn bad_token_and_invalid_input_are_refused_without_side_effects() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let mut bad = body("Boss", "pw", None);
    bad["token"] = json!("WRONG");
    assert_eq!(complete(&iso, bad).await.status, StatusCode::UNAUTHORIZED);
    let cases = [
        body("", "pw", None),
        body("has space", "pw", None),
        body(&"a".repeat(21), "pw", None),
        body("Boss", "", None),
        body("Boss", &"a".repeat(73), None),
        body("Boss", "pw", Some("not-a-serial")),
    ];
    for c in cases {
        let r = complete(&iso, c.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{c}");
    }
    let r = iso
        .call("POST", "/api/setup/complete", Some(json!({"token": TOKEN})))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!((iso.marker_rows().await, player_count(&iso).await), (0, 1));
    iso.cleanup().await;
}

#[tokio::test]
async fn a_failing_critical_check_blocks_completion() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    sqlx::query("DROP TABLE six_matches_played")
        .execute(&iso.pool)
        .await
        .unwrap();
    let r = complete(&iso, body("Boss", "pw", None)).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["detail"], "checks failed");
    assert_eq!((iso.marker_rows().await, player_count(&iso).await), (0, 1));
    iso.cleanup().await;
}

#[tokio::test]
async fn setup_works_when_the_stock_account_is_already_off() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    sqlx::query("UPDATE weblm_players SET approved = 'no' WHERE player_id = 1")
        .execute(&iso.pool)
        .await
        .unwrap();
    let r = complete(&iso, body("Boss", "pw", None)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(iso.audit_count("setup.default_admin_disabled").await, 0);
    iso.cleanup().await;
}

#[tokio::test]
async fn two_simultaneous_completions_produce_exactly_one_admin() {
    let Some(iso) = Iso::create().await else {
        return;
    };
    iso.arm_token();
    let (a, b) = tokio::join!(
        complete(&iso, body("First", "pw-a", None)),
        complete(&iso, body("Second", "pw-b", None)),
    );
    let mut codes = [a.status.as_u16(), b.status.as_u16()];
    codes.sort_unstable();
    assert_eq!(codes[0], 201, "{codes:?}");
    assert!(codes[1] == 404 || codes[1] == 409, "{codes:?}");
    assert_eq!(iso.marker_rows().await, 1);
    let (n,): (i64,) =
        sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_user_roles WHERE role = 'admin'")
            .fetch_one(&iso.pool)
            .await
            .unwrap();
    assert_eq!(n, 1);
    iso.cleanup().await;
}
