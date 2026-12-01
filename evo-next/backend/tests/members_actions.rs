//! Member actions against the real legacy tables: approve, reject, ban, unban, warn, history,
//! safety rules and the Sixserver login query that actually enforces bans.

mod common;

use axum::http::StatusCode;
use common::access::{make, Persona};
use common::members::*;
use common::send;
use serde_json::{json, Value};

#[tokio::test]
async fn approve_activates_pending_and_is_idempotent() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (actor, cookie) = make(&app, &pool, Persona::Moderator).await;
    let (id, _, _) = make_pending(&app, &pool).await;
    let r = post(&app, &url(id, "approve"), None, &cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["status"], "active");
    assert_eq!(r.body["data"]["id"], id);
    assert_eq!(
        player_state(&pool, id).await,
        ("yes".into(), 0, String::new())
    );
    assert_eq!(
        audit_for(&pool, "member.approve", id).await,
        vec![(Some(actor), None)]
    );
    let again = post(&app, &url(id, "approve"), None, &cookie).await;
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(audit_for(&pool, "member.approve", id).await.len(), 1);
}

#[tokio::test]
async fn approve_clears_a_rejection_but_refuses_a_banned_member() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::Moderator).await;
    let (id, _, _) = make_pending(&app, &pool).await;
    post(
        &app,
        &url(id, "reject"),
        Some(json!({"reason": "no"})),
        &cookie,
    )
    .await;
    let r = post(&app, &url(id, "approve"), None, &cookie).await;
    assert_eq!(r.body["data"]["status"], "active");
    assert_eq!(
        player_state(&pool, id).await,
        ("yes".into(), 0, String::new())
    );

    let b = post(&app, &url(id, "ban"), Some(json!({"reason": "r"})), &cookie).await;
    assert_eq!(b.status, StatusCode::OK);
    let r = post(&app, &url(id, "approve"), None, &cookie).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(player_state(&pool, id).await.0, "no");
}

#[tokio::test]
async fn reject_only_applies_to_pending() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (actor, cookie) = make(&app, &pool, Persona::Moderator).await;
    let (id, _, _) = make_pending(&app, &pool).await;
    let r = post(
        &app,
        &url(id, "reject"),
        Some(json!({"reason": "  fake serial "})),
        &cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["status"], "rejected");
    assert_eq!(r.body["data"]["rejectReason"], "fake serial");
    assert_eq!(
        player_state(&pool, id).await,
        ("no".into(), 1, "fake serial".into())
    );
    let audit = audit_for(&pool, "member.reject", id).await;
    assert_eq!(audit, vec![(Some(actor), Some("fake serial".to_string()))]);
    let twice = post(
        &app,
        &url(id, "reject"),
        Some(json!({"reason": "x"})),
        &cookie,
    )
    .await;
    assert_eq!(twice.status, StatusCode::CONFLICT);

    let (active, _, _) = make_active(&app, &pool).await;
    let r = post(
        &app,
        &url(active, "reject"),
        Some(json!({"reason": "x"})),
        &cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(player_state(&pool, active).await.0, "yes");
}

#[tokio::test]
async fn ban_blocks_the_sixserver_login_and_unban_restores_it() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (actor, cookie) = make(&app, &pool, Persona::Moderator).await;
    let (id, name, player_cookie) = make_active(&app, &pool).await;
    let hash = hash6_of(&pool, id).await;
    assert_eq!(sixserver_login(&pool, &hash).await, Some(id));
    assert_eq!(session_count(&pool, id).await, 1);

    let body = json!({"reason": " cheating ", "days": 7, "forumLink": "https://forum.example/t/1"});
    let before = now();
    let r = post(&app, &url(id, "ban"), Some(body), &cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(d["status"], "banned");
    assert_eq!(d["activeBan"]["reason"], "cheating");
    assert_eq!(d["activeBan"]["forumLink"], "https://forum.example/t/1");
    assert!(d["activeBan"]["expiresAt"].as_str().unwrap().ends_with('Z'));

    // THE critical check: the game server's own login query no longer finds the player.
    assert_eq!(sixserver_login(&pool, &hash).await, None);
    assert_eq!(player_state(&pool, id).await.0, "no");
    assert_eq!(session_count(&pool, id).await, 0);
    let me = get(&app, "/api/auth/me", &player_cookie).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    let row: (String, String, String, i64, i64, String, String) = sqlx::query_as(
        "SELECT userName, `type`, `active`, CAST(`date` AS SIGNED), CAST(expireDate AS SIGNED), \
         forumLink, reason FROM weblm_playerstatus WHERE userId = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (row.0.as_str(), row.1.as_str(), row.2.as_str()),
        (name.as_str(), "B", "Y")
    );
    assert!(row.3 >= before && row.3 <= now());
    assert_eq!(row.4, row.3 + 7 * 86_400);
    assert_eq!(
        (row.5.as_str(), row.6.as_str()),
        ("https://forum.example/t/1", "cheating")
    );
    let audit = audit_for(&pool, "member.ban", id).await;
    assert_eq!(audit, vec![(Some(actor), Some("cheating; 7d".to_string()))]);

    let dup = post(
        &app,
        &url(id, "ban"),
        Some(json!({"reason": "again"})),
        &cookie,
    )
    .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(status_rows(&pool, id, "B", "Y").await, 1);
    let login = send(
        &app,
        "POST",
        "/api/auth/login",
        Some(json!({"name": name, "password": "correct-horse-1"})),
        None,
    )
    .await;
    assert_eq!(
        (login.status, detail(&login).as_str()),
        (StatusCode::FORBIDDEN, "account is banned")
    );

    let r = post(&app, &url(id, "unban"), None, &cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["status"], "active");
    assert_eq!(r.body["data"]["activeBan"], Value::Null);
    assert_eq!(sixserver_login(&pool, &hash).await, Some(id));
    assert_eq!(status_rows(&pool, id, "B", "Y").await, 0);
    assert_eq!(status_rows(&pool, id, "B", "N").await, 1);
    assert_eq!(audit_for(&pool, "member.unban", id).await.len(), 1);
    let again = post(&app, &url(id, "unban"), None, &cookie).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn permanent_ban_has_zero_expiry_and_unban_keeps_a_rejection() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::AdminRole).await;
    let (id, _, _) = make_pending(&app, &pool).await;
    post(
        &app,
        &url(id, "reject"),
        Some(json!({"reason": "dup"})),
        &cookie,
    )
    .await;
    let r = post(
        &app,
        &url(id, "ban"),
        Some(json!({"reason": "worse"})),
        &cookie,
    )
    .await;
    assert_eq!(r.body["data"]["status"], "banned");
    assert_eq!(r.body["data"]["activeBan"]["expiresAt"], Value::Null);
    let (exp,): (i64,) = sqlx::query_as(
        "SELECT CAST(expireDate AS SIGNED) FROM weblm_playerstatus WHERE userId = ?",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(exp, 0);
    let audit = audit_for(&pool, "member.ban", id).await;
    assert_eq!(audit[0].1.as_deref(), Some("worse; permanent"));
    let r = post(&app, &url(id, "unban"), None, &cookie).await;
    assert_eq!(r.body["data"]["status"], "rejected");
    assert_eq!(
        player_state(&pool, id).await,
        ("no".into(), 1, "dup".into())
    );
}

#[tokio::test]
async fn ban_finishes_a_half_applied_ban_instead_of_refusing() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::Moderator).await;
    let (id, name, _) = make_active(&app, &pool).await;
    // Simulates a crash after the ban row was written but before approved was cleared.
    insert_status(&pool, id, &name, "B", "Y", 0, "half").await;
    let r = post(
        &app,
        &url(id, "ban"),
        Some(json!({"reason": "retry"})),
        &cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(player_state(&pool, id).await.0, "no");
    assert_eq!(status_rows(&pool, id, "B", "Y").await, 1);
    let again = post(
        &app,
        &url(id, "ban"),
        Some(json!({"reason": "retry"})),
        &cookie,
    )
    .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn warn_records_a_row_without_changing_status() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (actor, cookie) = make(&app, &pool, Persona::BanOnlyLegacy).await;
    let (id, _, _) = make_active(&app, &pool).await;
    let hash = hash6_of(&pool, id).await;
    let body = json!({"reason": "language", "days": 3, "forumLink": "http://f.example/1"});
    let r = post(&app, &url(id, "warn"), Some(body), &cookie).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(status_rows(&pool, id, "W", "Y").await, 1);
    assert_eq!(status_rows(&pool, id, "B", "Y").await, 0);
    assert_eq!(player_state(&pool, id).await.0, "yes");
    assert_eq!(sixserver_login(&pool, &hash).await, Some(id));
    let audit = audit_for(&pool, "member.warn", id).await;
    assert_eq!(audit, vec![(Some(actor), Some("language; 3d".to_string()))]);
}
