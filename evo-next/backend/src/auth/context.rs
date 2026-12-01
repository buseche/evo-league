//! Effective roles and permissions of the authenticated player, resolved once per request.
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use sqlx::MySqlPool;

use super::extractors::CurrentUser;
use super::permissions::Permission;
use super::roles::{effective, LegacyFlags, Role};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub player_id: i32,
    pub name: String,
    pub roles: Vec<Role>,
    pub permissions: Vec<Permission>,
}

impl AuthContext {
    pub fn has(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    pub fn is_admin(&self) -> bool {
        self.roles.contains(&Role::Admin)
    }
}

// Legacy flags travel as '!'-prefixed pseudo roles so one round trip serves both sources;
// '!' cannot appear in a stored role key.
const LOAD_SQL: &str = "\
    SELECT role AS v FROM evo_user_roles WHERE player_id = ? \
    UNION ALL SELECT '!admin_full' FROM weblm_admin WHERE player_id = ? AND admin_full = 'yes' \
    UNION ALL SELECT '!admin_ban' FROM weblm_admin WHERE player_id = ? AND admin_ban = 'yes' \
    UNION ALL SELECT '!mod_full' FROM weblm_admin WHERE player_id = ? AND mod_full = 'yes'";

pub async fn load(pool: &MySqlPool, player_id: i32, name: String) -> Result<AuthContext, AppError> {
    let rows: Vec<(String,)> = sqlx::query_as(LOAD_SQL)
        .bind(player_id)
        .bind(player_id)
        .bind(player_id)
        .bind(player_id)
        .fetch_all(pool)
        .await?;
    let mut legacy = LegacyFlags::default();
    let mut explicit = Vec::new();
    for (v,) in &rows {
        match v.as_str() {
            "!admin_full" => legacy.admin_full = true,
            "!admin_ban" => legacy.admin_ban = true,
            "!mod_full" => legacy.mod_full = true,
            // A stored role this build no longer knows grants nothing.
            other => explicit.extend(Role::parse(other)),
        }
    }
    let eff = effective(&explicit, legacy);
    Ok(AuthContext {
        player_id,
        name,
        roles: eff.roles,
        permissions: eff.permissions,
    })
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?;
        load(&state.pool, user.id, user.name).await
    }
}
