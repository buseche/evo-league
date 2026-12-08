//! PUT /api/me/serial: replaces the game serial and recomputes hash6, gated by the password.

mod common;

use axum::http::StatusCode;
use common::tourney::{ctx, Ctx};
use common::{send, SERIAL};
use evo_next::auth::hash6::compute_hash6;
use serde_json::{json, Value};

const PASSWORD: &str = "correct-horse-1";
const NEW_SERIAL: &str = "ZZZZ-YYYY-XXXX-WWWW-VVVV";

async fn put(c: &Ctx, cookie: Option<&str>, body: Value) -> common::Reply {
    send(&c.app, "PUT", "/api/me/serial", Some(body), cookie).await
}

async fn stored(c: &Ctx) -> (String, String, String) {
    sqlx::query_as("SELECT name, serial6, hash6 FROM weblm_players WHERE player_id = ?")
        .bind(c.user_id)
        .fetch_one(&c.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn requires_a_session() {
    let Some(c) = ctx().await else { return };
    let r = put(
        &c,
        None,
        json!({"serial": NEW_SERIAL, "password": PASSWORD}),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn replaces_serial_and_hash6_and_never_echoes_it() {
    let Some(c) = ctx().await else { return };
    let (name, _, _) = stored(&c).await;
    let r = put(
        &c,
        Some(&c.user),
        json!({"serial": NEW_SERIAL, "password": PASSWORD}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["hasSerial"], json!(true));
    let (_, serial6, hash6) = stored(&c).await;
    assert_eq!(serial6, NEW_SERIAL.replace('-', ""));
    assert_eq!(hash6, compute_hash6(&serial6, &name, PASSWORD).unwrap());
    let shown = format!("{}{}", r.body, c.get_me(&c.user).await);
    assert!(!shown.contains(&serial6) && !shown.contains(NEW_SERIAL));
}

#[tokio::test]
async fn adds_a_serial_to_a_legacy_account_and_is_idempotent() {
    let Some(c) = ctx().await else { return };
    sqlx::query("UPDATE weblm_players SET serial6 = '' WHERE player_id = ?")
        .bind(c.user_id)
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(c.get_me(&c.user).await["hasSerial"], json!(false));
    let body = json!({"serial": SERIAL, "password": PASSWORD});
    assert_eq!(
        put(&c, Some(&c.user), body.clone()).await.status,
        StatusCode::OK
    );
    assert_eq!(c.get_me(&c.user).await["hasSerial"], json!(true));
    // Same serial again matches the caller's own hash6: not a conflict.
    assert_eq!(put(&c, Some(&c.user), body).await.status, StatusCode::OK);
}

#[tokio::test]
async fn wrong_password_is_forbidden_and_changes_nothing() {
    let Some(c) = ctx().await else { return };
    let before = stored(&c).await;
    let r = put(
        &c,
        Some(&c.user),
        json!({"serial": NEW_SERIAL, "password": "nope-nope-1"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(stored(&c).await, before);
}

#[tokio::test]
async fn invalid_serial_is_unprocessable() {
    let Some(c) = ctx().await else { return };
    let before = stored(&c).await;
    for serial in ["123", "", "ABCD-EFGH-IJKL-MNOP-QR!T"] {
        let r = put(
            &c,
            Some(&c.user),
            json!({"serial": serial, "password": PASSWORD}),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{serial}");
    }
    assert_eq!(stored(&c).await, before);
}

#[tokio::test]
async fn hash6_owned_by_another_player_is_a_conflict() {
    let Some(c) = ctx().await else { return };
    let (name, _, _) = stored(&c).await;
    let taken = compute_hash6(&NEW_SERIAL.replace('-', ""), &name, PASSWORD).unwrap();
    let (other, _) = c.session_player().await;
    sqlx::query("UPDATE weblm_players SET hash6 = ? WHERE player_id = ?")
        .bind(&taken)
        .bind(other)
        .execute(&c.pool)
        .await
        .unwrap();
    let before = stored(&c).await;
    let r = put(
        &c,
        Some(&c.user),
        json!({"serial": NEW_SERIAL, "password": PASSWORD}),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(stored(&c).await, before);
}

#[tokio::test]
async fn unknown_or_missing_fields_are_rejected() {
    let Some(c) = ctx().await else { return };
    for body in [
        json!({"serial": NEW_SERIAL}),
        json!({"password": PASSWORD}),
        json!({"serial": NEW_SERIAL, "password": PASSWORD, "extra": 1}),
    ] {
        let r = put(&c, Some(&c.user), body).await;
        assert!(r.status.is_client_error(), "{:?}", r.status);
    }
}
