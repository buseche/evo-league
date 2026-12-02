//! /api/admin/roles*: catalogue, assignment listing and replacement, guards and audit entries.

mod common;

use axum::http::StatusCode;
use axum::Router;
use common::access::{audit_count, grant_role, make, set_legacy, Persona};
use common::{build_state, register_player, send, unique_name};
use evo_next::routes::build_router;
use serde_json::{json, Value};
use sqlx::MySqlPool;

struct Env {
    pool: MySqlPool,
    app: Router,
    admin_id: i32,
    admin: String,
}

async fn env() -> Option<Env> {
    let (pool, state) = build_state(true, false).await?;
    let app = build_router(state);
    let (admin_id, admin) = make(&app, &pool, Persona::AdminRole).await;
    Some(Env {
        pool,
        app,
        admin_id,
        admin,
    })
}

impl Env {
    async fn req(&self, method: &str, uri: &str, body: Option<Value>) -> common::Reply {
        send(&self.app, method, uri, body, Some(&self.admin)).await
    }

    async fn player(&self) -> i32 {
        register_player(&self.app, &self.pool, &unique_name())
            .await
            .0
    }
}

fn assign_uri(id: i32) -> String {
    format!("/api/admin/roles/assignments/{id}")
}

#[tokio::test]
async fn catalogue_lists_roles_and_permissions_in_spanish() {
    let Some(e) = env().await else { return };
    let r = e.req("GET", "/api/admin/roles", None).await;
    assert_eq!(r.status, StatusCode::OK);
    let d = &r.body["data"];
    let keys: Vec<&str> = d["roles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["admin", "moderator", "organizer"]);
    assert_eq!(d["roles"][2]["label"], "Organizador de torneos");
    assert_eq!(
        d["roles"][2]["permissions"],
        json!(["patches.manage", "tournaments.manage"])
    );
    assert_eq!(d["permissions"].as_array().unwrap().len(), 8);
    assert!(d["permissions"][0]["label"].is_string());
}

#[tokio::test]
async fn assign_replace_and_clear_with_audit_entries() {
    let Some(e) = env().await else { return };
    let target = e.player().await;
    let r = e
        .req(
            "PUT",
            &assign_uri(target),
            Some(json!({"roles": ["organizer", "moderator", "organizer"]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["playerId"], target);
    assert_eq!(r.body["data"]["roles"], json!(["moderator", "organizer"]));
    assert_eq!(r.body["data"]["implicitRoles"], json!([]));
    let r = e
        .req(
            "PUT",
            &assign_uri(target),
            Some(json!({"roles": ["admin"]})),
        )
        .await;
    assert_eq!(r.body["data"]["roles"], json!(["admin"]));
    let r = e
        .req("PUT", &assign_uri(target), Some(json!({"roles": []})))
        .await;
    assert_eq!(r.body["data"]["roles"], json!([]));
    let (n,): (i64,) =
        sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_user_roles WHERE player_id = ?")
            .bind(target)
            .fetch_one(&e.pool)
            .await
            .unwrap();
    assert_eq!(n, 0);
    assert_eq!(audit_count(&e.pool, "role.assign", e.admin_id).await, 3);
    let (d,): (Option<String>,) = sqlx::query_as(
        "SELECT details FROM evo_audit_log WHERE action = 'role.assign' AND target_player_id = ? ORDER BY id LIMIT 1",
    )
    .bind(target)
    .fetch_one(&e.pool)
    .await
    .unwrap();
    assert_eq!(d.as_deref(), Some("moderator,organizer"));
}

#[tokio::test]
async fn granted_role_takes_effect_on_the_target_session() {
    let Some(e) = env().await else { return };
    let (target, cookie) = register_player(&e.app, &e.pool, &unique_name()).await;
    let denied = send(&e.app, "GET", "/api/admin/patches", None, Some(&cookie)).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    e.req(
        "PUT",
        &assign_uri(target),
        Some(json!({"roles": ["organizer"]})),
    )
    .await;
    let ok = send(&e.app, "GET", "/api/admin/patches", None, Some(&cookie)).await;
    assert_eq!(ok.status, StatusCode::OK);
}

#[tokio::test]
async fn invalid_assignments_are_rejected() {
    let Some(e) = env().await else { return };
    let target = e.player().await;
    let r = e
        .req(
            "PUT",
            &assign_uri(target),
            Some(json!({"roles": ["admin", "root"]})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e.req("PUT", &assign_uri(target), Some(json!({}))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .req(
            "PUT",
            "/api/admin/roles/assignments/abc",
            Some(json!({"roles": []})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.headers["content-type"], "application/problem+json");
    let r = e
        .req(
            "PUT",
            &assign_uri(2_000_000_000),
            Some(json!({"roles": []})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .req("PUT", &assign_uri(e.admin_id), Some(json!({"roles": []})))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["detail"], "cannot change your own roles");
    assert_eq!(audit_count(&e.pool, "role.assign", e.admin_id).await, 0);
}

#[tokio::test]
async fn listing_without_q_shows_only_holders_with_implicit_parts() {
    let Some(e) = env().await else { return };
    let plain = e.player().await;
    let org = e.player().await;
    let ban = e.player().await;
    grant_role(&e.pool, org, "organizer").await;
    set_legacy(&e.pool, ban, "", "yes", "yes").await;
    let r = e
        .req("GET", "/api/admin/roles/assignments?limit=50", None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let mut seen = std::collections::HashMap::new();
    let mut cursor = r.body["data"]["nextCursor"].clone();
    let mut items: Vec<Value> = r.body["data"]["items"].as_array().unwrap().clone();
    while let Some(c) = cursor.as_i64() {
        let r = e
            .req(
                "GET",
                &format!("/api/admin/roles/assignments?limit=50&cursor={c}"),
                None,
            )
            .await;
        items.extend(r.body["data"]["items"].as_array().unwrap().clone());
        cursor = r.body["data"]["nextCursor"].clone();
    }
    for it in &items {
        seen.insert(it["playerId"].as_i64().unwrap(), it.clone());
    }
    assert!(!seen.contains_key(&i64::from(plain)));
    assert_eq!(seen[&i64::from(org)]["roles"], json!(["organizer"]));
    assert_eq!(seen[&i64::from(ban)]["implicitRoles"], json!(["moderator"]));
    assert_eq!(
        seen[&i64::from(ban)]["implicitPermissions"],
        json!(["players.ban"])
    );
    assert_eq!(seen[&i64::from(ban)]["roles"], json!([]));
}

#[tokio::test]
async fn search_finds_plain_players_and_paginates_by_player_id() {
    let Some(e) = env().await else { return };
    let tag = unique_name();
    let tag = &tag[tag.len() - 8..];
    let mut ids = Vec::new();
    for i in 0..3 {
        ids.push(
            register_player(&e.app, &e.pool, &format!("pg{tag}{i}"))
                .await
                .0,
        );
    }
    let base = format!("/api/admin/roles/assignments?q=pg{tag}&limit=2");
    let p1 = e.req("GET", &base, None).await;
    let items = p1.body["data"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["playerId"], ids[0]);
    assert_eq!(items[0]["roles"], json!([]));
    let next = p1.body["data"]["nextCursor"].as_i64().unwrap();
    assert_eq!(next, i64::from(ids[1]));
    let p2 = e.req("GET", &format!("{base}&cursor={next}"), None).await;
    assert_eq!(p2.body["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(p2.body["data"]["items"][0]["playerId"], ids[2]);
    assert!(p2.body["data"]["nextCursor"].is_null());
    // LIKE wildcards in q are literals; scoped to this test's tag because other suites register
    // players whose names really contain '%'.
    let r = e
        .req(
            "GET",
            &format!("/api/admin/roles/assignments?q=pg{tag}%25"),
            None,
        )
        .await;
    assert!(r.body["data"]["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn bad_listing_params_are_422() {
    let Some(e) = env().await else { return };
    for q in ["limit=0", "limit=51", "limit=x", "cursor=0", "cursor=abc"] {
        let r = e
            .req("GET", &format!("/api/admin/roles/assignments?{q}"), None)
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{q}");
    }
    for q in ["limit=0", "limit=101", "cursor=-1"] {
        let r = e.req("GET", &format!("/api/admin/audit?{q}"), None).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{q}");
    }
}
