//! Helpers for role/permission tests: players with a given access profile.
use axum::Router;
use sqlx::MySqlPool;

use super::{register_player, unique_name};

#[derive(Clone, Copy, Debug)]
pub enum Persona {
    Plain,
    Organizer,
    Moderator,
    AdminRole,
    AdminLegacy,
    BanOnlyLegacy,
}

impl Persona {
    pub const ALL: [Persona; 6] = [
        Self::Plain,
        Self::Organizer,
        Self::Moderator,
        Self::AdminRole,
        Self::AdminLegacy,
        Self::BanOnlyLegacy,
    ];
}

pub async fn grant_role(pool: &MySqlPool, player_id: i32, role: &str) {
    sqlx::query(
        "INSERT INTO evo_user_roles (player_id, role, granted_at) VALUES (?, ?, UTC_TIMESTAMP())",
    )
    .bind(player_id)
    .bind(role)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn set_legacy(pool: &MySqlPool, player_id: i32, full: &str, ban: &str, moder: &str) {
    sqlx::query(
        "INSERT INTO weblm_admin (player_id, admin_full, admin_ban, mod_full) VALUES (?, ?, ?, ?)",
    )
    .bind(player_id)
    .bind(full)
    .bind(ban)
    .bind(moder)
    .execute(pool)
    .await
    .unwrap();
}

/// Registers a fresh player and gives it the access profile; returns (id, cookie).
pub async fn make(app: &Router, pool: &MySqlPool, persona: Persona) -> (i32, String) {
    let (id, cookie) = register_player(app, pool, &unique_name()).await;
    match persona {
        Persona::Plain => {}
        Persona::Organizer => grant_role(pool, id, "organizer").await,
        Persona::Moderator => grant_role(pool, id, "moderator").await,
        Persona::AdminRole => grant_role(pool, id, "admin").await,
        Persona::AdminLegacy => set_legacy(pool, id, "yes", "no", "no").await,
        Persona::BanOnlyLegacy => set_legacy(pool, id, "", "yes", "no").await,
    }
    (id, cookie)
}

pub async fn audit_count(pool: &MySqlPool, action: &str, actor: i32) -> i64 {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM evo_audit_log WHERE action = ? AND actor_id = ?",
    )
    .bind(action)
    .bind(actor)
    .fetch_one(pool)
    .await
    .unwrap();
    n
}
