//! Member management safety rules, history and the login messages that follow from actions.

mod common;

use axum::http::StatusCode;
use common::access::{make, Persona};
use common::members::*;
use common::send;
use serde_json::{json, Value};

#[tokio::test]
async fn history_shape_order_cap_and_404() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::BanOnlyLegacy).await;
    let (id, name, _) = make_active(&app, &pool).await;
    insert_status(&pool, id, &name, "W", "Y", 0, "first").await;
    insert_status(&pool, id, &name, "B", "Y", now() - 50, "second").await;
    insert_status(&pool, id, &name, "I", "N", 0, "third").await;
    let r = get(&app, &format!("/api/admin/members/{id}/history"), &cookie).await;
    assert_eq!(r.status, StatusCode::OK);
    let items = r.body["data"].as_array().unwrap();
    let reasons: Vec<&str> = items
        .iter()
        .map(|i| i["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons, ["third", "second", "first"]);
    let first = &items[2];
    assert_eq!(first["type"], "W");
    assert_eq!(first["active"], true);
    assert_eq!(first["forumLink"], Value::Null);
    assert_eq!(first["expiresAt"], Value::Null);
    assert!(first["createdAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!(items[1]["active"], false, "expired ban is not active");
    assert!(items[1]["expiresAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!(items[0]["active"], false);
    assert_eq!(first.as_object().unwrap().len(), 7);

    for i in 0..105 {
        insert_status(&pool, id, &name, "W", "N", 0, &format!("w{i}")).await;
    }
    let r = get(&app, &format!("/api/admin/members/{id}/history"), &cookie).await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 100);
    let r = get(&app, "/api/admin/members/999999999/history", &cookie).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn moderators_cannot_act_on_admins_or_themselves() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (moderator, mcookie) = make(&app, &pool, Persona::Moderator).await;
    let (admin, acookie) = make(&app, &pool, Persona::AdminRole).await;
    let (legacy_admin, _) = make(&app, &pool, Persona::AdminLegacy).await;
    let (peer, _) = make(&app, &pool, Persona::Moderator).await;
    let body = Some(json!({"reason": "x"}));
    for target in [admin, legacy_admin] {
        for (action, b) in [
            ("approve", None),
            ("reject", body.clone()),
            ("ban", body.clone()),
            ("unban", None),
            ("warn", body.clone()),
        ] {
            let r = post(&app, &url(target, action), b, &mcookie).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{action} {target}");
            assert_eq!(detail(&r), "insufficient privileges for this member");
        }
        assert_eq!(status_rows(&pool, target, "B", "Y").await, 0);
        assert_eq!(player_state(&pool, target).await.0, "yes");
    }
    // Same permissions is fine: a moderator may act on another moderator.
    let r = post(&app, &url(peer, "warn"), body.clone(), &mcookie).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    // Self action is a conflict for everyone, admins included.
    for (me, cookie) in [(moderator, &mcookie), (admin, &acookie)] {
        for (action, b) in [
            ("approve", None),
            ("reject", body.clone()),
            ("ban", body.clone()),
            ("unban", None),
            ("warn", body.clone()),
        ] {
            let r = post(&app, &url(me, action), b, cookie).await;
            assert_eq!(r.status, StatusCode::CONFLICT, "{action} {me}");
        }
    }
    assert_eq!(player_state(&pool, moderator).await.0, "yes");
    // An admin can ban a moderator.
    let r = post(&app, &url(moderator, "ban"), body, &acookie).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["data"]["roles"], json!(["moderator"]));
}

#[tokio::test]
async fn ban_only_officer_cannot_touch_an_approver() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::BanOnlyLegacy).await;
    let (moderator, _) = make(&app, &pool, Persona::Moderator).await;
    let (plain, _, _) = make_active(&app, &pool).await;
    let r = post(
        &app,
        &url(moderator, "ban"),
        Some(json!({"reason": "x"})),
        &cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = post(
        &app,
        &url(plain, "ban"),
        Some(json!({"reason": "x"})),
        &cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_member_is_404_for_every_action() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::AdminRole).await;
    let body = Some(json!({"reason": "x"}));
    for (action, b) in [
        ("approve", None),
        ("reject", body.clone()),
        ("ban", body.clone()),
        ("unban", None),
        ("warn", body),
    ] {
        let r = post(&app, &url(999_999_999, action), b, &cookie).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{action}");
    }
}

#[tokio::test]
async fn login_messages_distinguish_banned_rejected_and_pending() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = make(&app, &pool, Persona::Moderator).await;
    let login = |name: String| {
        let app = app.clone();
        async move {
            let b = json!({"name": name, "password": "correct-horse-1"});
            send(&app, "POST", "/api/auth/login", Some(b), None).await
        }
    };
    let (pending, pname, _) = make_pending(&app, &pool).await;
    let r = login(pname.clone()).await;
    assert_eq!(
        (r.status, detail(&r).as_str()),
        (StatusCode::FORBIDDEN, "account pending approval")
    );
    post(
        &app,
        &url(pending, "reject"),
        Some(json!({"reason": "fake serial"})),
        &cookie,
    )
    .await;
    let r = login(pname.clone()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(detail(&r), "registration rejected: fake serial");
    sqlx::query("UPDATE weblm_players SET rejectReason = '' WHERE player_id = ?")
        .bind(pending)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(detail(&login(pname.clone()).await), "registration rejected");
    post(
        &app,
        &url(pending, "ban"),
        Some(json!({"reason": "b"})),
        &cookie,
    )
    .await;
    assert_eq!(detail(&login(pname.clone()).await), "account is banned");
    post(&app, &url(pending, "unban"), None, &cookie).await;
    assert_eq!(detail(&login(pname).await), "registration rejected");
}
