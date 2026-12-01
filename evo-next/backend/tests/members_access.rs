//! Member management: permission matrix, validation order, list filters and counts.

mod common;

use axum::http::StatusCode;
use common::access::{make, Persona};
use common::members::{detail, get, make_pending, post};
use common::{build_state, send};
use evo_next::routes::build_router;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Either,
    Approve,
    Ban,
}

fn endpoints() -> Vec<(Need, &'static str, &'static str, Option<Value>)> {
    let b = Some(json!({"reason": "x"}));
    vec![
        (Need::Either, "GET", "/api/admin/members", None),
        (Need::Either, "GET", "/api/admin/members/counts", None),
        (
            Need::Approve,
            "POST",
            "/api/admin/members/abc/approve",
            None,
        ),
        (
            Need::Approve,
            "POST",
            "/api/admin/members/abc/reject",
            b.clone(),
        ),
        (Need::Ban, "POST", "/api/admin/members/abc/ban", b.clone()),
        (Need::Ban, "POST", "/api/admin/members/abc/unban", None),
        (Need::Ban, "POST", "/api/admin/members/abc/warn", b),
        (Need::Ban, "GET", "/api/admin/members/abc/history", None),
    ]
}

fn allowed(p: Persona, need: Need) -> bool {
    match p {
        Persona::AdminRole | Persona::AdminLegacy | Persona::Moderator => true,
        Persona::BanOnlyLegacy => matches!(need, Need::Either | Need::Ban),
        Persona::Plain | Persona::Organizer => false,
    }
}

#[tokio::test]
async fn anonymous_is_401_everywhere() {
    let Some((_pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    for (_, m, uri, body) in endpoints() {
        let r = send(&app, m, uri, body, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[tokio::test]
async fn personas_are_403_or_reach_the_handler() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    for persona in Persona::ALL {
        let (_, cookie) = make(&app, &pool, persona).await;
        for (need, m, uri, body) in endpoints() {
            let r = send(&app, m, uri, body, Some(&cookie)).await;
            let list_like = uri.ends_with("members") || uri.ends_with("counts");
            let want = match (allowed(persona, need), list_like) {
                (false, _) => StatusCode::FORBIDDEN,
                (true, true) => StatusCode::OK,
                // Non-numeric id: the guard passed, so the handler answers 404.
                (true, false) => StatusCode::NOT_FOUND,
            };
            assert_eq!(r.status, want, "{persona:?} {m} {uri}");
        }
    }
}

#[tokio::test]
async fn forbidden_message_names_both_list_permissions() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, plain) = make(&app, &pool, Persona::Plain).await;
    let r = get(&app, "/api/admin/members?status=bogus", &plain).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(
        detail(&r),
        "missing permission players.approve or players.ban"
    );
    let r = post(&app, "/api/admin/members/abc/ban", Some(json!({})), &plain).await;
    assert_eq!(
        (r.status, detail(&r).as_str()),
        (StatusCode::FORBIDDEN, "missing permission players.ban")
    );
}

#[tokio::test]
async fn validation_comes_after_authorization() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, moderator) = make(&app, &pool, Persona::Moderator).await;
    for (q, want) in [
        ("status=bogus", 422),
        ("limit=0", 422),
        ("limit=51", 422),
        ("cursor=0", 422),
        ("cursor=abc", 422),
    ] {
        let r = get(&app, &format!("/api/admin/members?{q}"), &moderator).await;
        assert_eq!(r.status.as_u16(), want, "{q}");
    }
    let (id, _, _) = make_pending(&app, &pool).await;
    for body in [
        json!({}),
        json!({"reason": "  "}),
        json!({"reason": "x", "days": 0}),
        json!({"reason": "x", "days": 3651}),
        json!({"reason": "x", "days": 1.5}),
        json!({"reason": "x", "forumLink": "ftp://f"}),
        json!({"reason": "x".repeat(101)}),
    ] {
        for action in ["ban", "warn"] {
            let r = post(
                &app,
                &format!("/api/admin/members/{id}/{action}"),
                Some(body.clone()),
                &moderator,
            )
            .await;
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{action} {body}"
            );
        }
    }
    let long = json!({"reason": "x".repeat(51)});
    let r = post(
        &app,
        &format!("/api/admin/members/{id}/reject"),
        Some(long),
        &moderator,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = post(&app, "/api/admin/members/0/approve", None, &moderator).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = post(
        &app,
        "/api/admin/members/999999999/approve",
        None,
        &moderator,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}
