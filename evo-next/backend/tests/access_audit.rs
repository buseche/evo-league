//! /api/admin/audit listing and the last-administrator guard.

mod common;

use axum::http::StatusCode;
use axum::Router;
use common::access::{grant_role, make, set_legacy, Persona};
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
async fn audit_listing_is_newest_first_with_names_and_pages() {
    let Some(e) = env().await else { return };
    let target = e.player().await;
    for roles in [json!(["organizer"]), json!(["moderator"]), json!([])] {
        e.req("PUT", &assign_uri(target), Some(json!({"roles": roles})))
            .await;
    }
    let p1 = e.req("GET", "/api/admin/audit?limit=2", None).await;
    assert_eq!(p1.status, StatusCode::OK);
    let items = p1.body["data"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(items[0]["id"].as_i64() > items[1]["id"].as_i64());
    assert_eq!(items[0]["action"], "role.assign");
    assert_eq!(items[0]["actorId"], e.admin_id);
    assert_eq!(items[0]["targetId"], target);
    assert!(items[0]["actorName"].is_string() && items[0]["targetName"].is_string());
    assert!(items[0]["details"].is_null());
    assert_eq!(items[1]["details"], "moderator");
    assert!(items[0]["createdAt"].as_str().unwrap().ends_with('Z'));
    let next = p1.body["data"]["nextCursor"].as_i64().unwrap();
    let p2 = e
        .req(
            "GET",
            &format!("/api/admin/audit?limit=2&cursor={next}"),
            None,
        )
        .await;
    let first = &p2.body["data"]["items"][0];
    assert_eq!(first["details"], "organizer");
    assert!(first["id"].as_i64().unwrap() < next);
}

#[tokio::test]
async fn last_administrator_cannot_be_demoted() {
    let Some(e) = env().await else { return };
    // The shared test DB accumulates admins from other suites; clear them so the guard is
    // observable. Safe because every suite registers its own admins (tests run serially).
    sqlx::query("UPDATE weblm_admin SET admin_full = 'no'")
        .execute(&e.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM evo_user_roles WHERE role = 'admin'")
        .execute(&e.pool)
        .await
        .unwrap();
    let (sole, _) = register_player(&e.app, &e.pool, &unique_name()).await;
    let actor = e.player().await;
    grant_role(&e.pool, sole, "admin").await;
    let err = evo_next::access::service::assign(&e.pool, actor, sole, &[]).await;
    assert!(matches!(err, Err(evo_next::error::AppError::Conflict(_))));
    // Keeping the role while changing others is fine.
    let keep = [
        evo_next::auth::roles::Role::Admin,
        evo_next::auth::roles::Role::Moderator,
    ];
    assert!(
        evo_next::access::service::assign(&e.pool, actor, sole, &keep)
            .await
            .is_ok()
    );
    // A second administrator (legacy flag counts) makes the demotion legal.
    let (other, _) = register_player(&e.app, &e.pool, &unique_name()).await;
    set_legacy(&e.pool, other, "yes", "no", "no").await;
    assert!(evo_next::access::service::assign(&e.pool, actor, sole, &[])
        .await
        .is_ok());
}
