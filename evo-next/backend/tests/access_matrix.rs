//! Permission matrix: personas x representative endpoints of every guarded group, plus /me.

mod common;

use axum::http::StatusCode;
use common::access::{make, Persona};
use common::{build_state, send};
use evo_next::routes::build_router;
use serde_json::{json, Value};

struct Endpoint {
    group: &'static str,
    method: &'static str,
    uri: &'static str,
    body: Option<Value>,
    ok: StatusCode,
}

fn endpoints() -> Vec<Endpoint> {
    let ep = |group, method, uri, body, ok| Endpoint {
        group,
        method,
        uri,
        body,
        ok,
    };
    vec![
        ep(
            "tournaments",
            "GET",
            "/api/admin/players?q=zz",
            None,
            StatusCode::OK,
        ),
        ep("patches", "GET", "/api/admin/patches", None, StatusCode::OK),
        ep("lobbies", "GET", "/api/admin/lobbies", None, StatusCode::OK),
        ep(
            "branding",
            "DELETE",
            "/api/admin/branding/logo",
            None,
            StatusCode::NO_CONTENT,
        ),
        // Permitted callers reach body validation (422) because confirm is false.
        ep(
            "restart",
            "POST",
            "/api/admin/server/restart",
            Some(json!({"confirm": false})),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ep("roles", "GET", "/api/admin/roles", None, StatusCode::OK),
        // Permitted callers reach body validation (422) because the title is empty.
        ep(
            "guide",
            "PUT",
            "/api/admin/guide",
            Some(json!({"title": "", "body": ""})),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ]
}

fn allowed(persona: Persona, group: &str) -> bool {
    match persona {
        Persona::AdminRole | Persona::AdminLegacy => true,
        Persona::Organizer => matches!(group, "tournaments" | "patches"),
        Persona::Plain | Persona::Moderator | Persona::BanOnlyLegacy => false,
    }
}

#[tokio::test]
async fn anonymous_is_401_everywhere() {
    let Some((_pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    for e in endpoints() {
        let r = send(&app, e.method, e.uri, e.body.clone(), None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", e.uri);
    }
}

#[tokio::test]
async fn personas_get_403_or_success_per_group() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    for persona in Persona::ALL {
        let (_, cookie) = make(&app, &pool, persona).await;
        for e in endpoints() {
            let r = send(&app, e.method, e.uri, e.body.clone(), Some(&cookie)).await;
            let want = if allowed(persona, e.group) {
                e.ok
            } else {
                StatusCode::FORBIDDEN
            };
            assert_eq!(r.status, want, "{persona:?} {} {}", e.method, e.uri);
        }
    }
}

#[tokio::test]
async fn forbidden_wins_over_body_and_id_validation() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, plain) = make(&app, &pool, Persona::Plain).await;
    let r = send(
        &app,
        "PUT",
        "/api/admin/roles/assignments/abc",
        Some(json!({"x": 1})),
        Some(&plain),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = send(
        &app,
        "POST",
        "/api/admin/tournaments",
        Some(json!({})),
        Some(&plain),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

fn me_shape(persona: Persona) -> (bool, Vec<&'static str>, Vec<&'static str>) {
    let all = vec![
        "branding.manage",
        "guide.manage",
        "lobbies.manage",
        "patches.manage",
        "players.approve",
        "players.ban",
        "roles.manage",
        "server.restart",
        "tournaments.manage",
    ];
    match persona {
        Persona::Plain => (false, vec![], vec![]),
        Persona::Organizer => (
            false,
            vec!["organizer"],
            vec!["patches.manage", "tournaments.manage"],
        ),
        Persona::Moderator => (
            false,
            vec!["moderator"],
            vec!["players.approve", "players.ban"],
        ),
        Persona::AdminRole | Persona::AdminLegacy => (true, vec!["admin"], all),
        Persona::BanOnlyLegacy => (false, vec![], vec!["players.ban"]),
    }
}

#[tokio::test]
async fn me_reports_roles_and_permissions_for_each_persona() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    for persona in Persona::ALL {
        let (id, cookie) = make(&app, &pool, persona).await;
        let r = send(&app, "GET", "/api/auth/me", None, Some(&cookie)).await;
        let d = &r.body["data"];
        let (is_admin, roles, perms) = me_shape(persona);
        assert_eq!(d["id"], id, "{persona:?}");
        assert_eq!(d["isAdmin"], is_admin, "{persona:?}");
        assert_eq!(d["roles"], json!(roles), "{persona:?}");
        assert_eq!(d["permissions"], json!(perms), "{persona:?}");
    }
}

#[tokio::test]
async fn mod_full_legacy_flag_is_an_implicit_moderator() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (id, cookie) = common::register_player(&app, &pool, &common::unique_name()).await;
    common::access::set_legacy(&pool, id, "", "no", "yes").await;
    let r = send(&app, "GET", "/api/auth/me", None, Some(&cookie)).await;
    assert_eq!(r.body["data"]["roles"], json!(["moderator"]));
    assert_eq!(
        r.body["data"]["permissions"],
        json!(["players.approve", "players.ban"])
    );
}
