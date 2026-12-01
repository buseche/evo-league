use std::collections::HashMap;

use sqlx::{MySqlConnection, MySqlPool};

use super::repo::{self, Candidate};
use super::views::{AssignmentPage, AssignmentView};
use crate::audit;
use crate::auth::roles::{effective, Effective, LegacyFlags, Role};
use crate::error::AppError;
use crate::players::service::slice_page;

pub async fn list(
    pool: &MySqlPool,
    cursor: Option<i64>,
    limit: i64,
    pattern: Option<&str>,
) -> Result<AssignmentPage, AppError> {
    let mut conn = pool.acquire().await?;
    // One extra row tells whether another page exists.
    let rows = repo::candidates(&mut conn, cursor, limit + 1, pattern).await?;
    let (rows, next_cursor) = slice_page(rows, limit, |c| c.id);
    Ok(AssignmentPage {
        items: build_views(&mut conn, rows).await?,
        next_cursor,
    })
}

async fn build_views(
    conn: &mut MySqlConnection,
    rows: Vec<Candidate>,
) -> Result<Vec<AssignmentView>, AppError> {
    let ids: Vec<i32> = rows
        .iter()
        .filter_map(|c| i32::try_from(c.id).ok())
        .collect();
    let mut roles: HashMap<i32, Vec<Role>> = HashMap::new();
    for (id, key) in repo::explicit_roles(conn, &ids).await? {
        roles.entry(id).or_default().extend(Role::parse(&key));
    }
    let flags: HashMap<i32, LegacyFlags> = repo::legacy_flags(conn, &ids)
        .await?
        .into_iter()
        .map(|r| {
            let f = LegacyFlags {
                admin_full: r.admin_full > 0,
                admin_ban: r.admin_ban > 0,
                mod_full: r.mod_full > 0,
            };
            (r.player_id, f)
        })
        .collect();
    Ok(rows
        .into_iter()
        .filter_map(|c| {
            let id = i32::try_from(c.id).ok()?;
            let legacy = flags.get(&id).copied().unwrap_or_default();
            let mut explicit = roles.remove(&id).unwrap_or_default();
            explicit.sort_by_key(|r| r.as_str());
            explicit.dedup();
            Some(AssignmentView {
                player_id: id,
                name: c.name,
                roles: explicit.iter().map(|r| r.as_str()).collect(),
                implicit_roles: legacy.implicit_roles().iter().map(|r| r.as_str()).collect(),
                implicit_permissions: legacy
                    .implicit_permissions()
                    .iter()
                    .map(|p| p.as_str())
                    .collect(),
            })
        })
        .collect())
}

/// Replaces the explicit role set of `target` in one transaction together with its audit entry.
pub async fn assign(
    pool: &MySqlPool,
    actor_id: i32,
    target_id: i32,
    wanted: &[Role],
) -> Result<AssignmentView, AppError> {
    if actor_id == target_id {
        return Err(AppError::Conflict("cannot change your own roles".into()));
    }
    let mut tx = pool.begin().await?;
    repo::lock_admin_roles(&mut tx).await?;
    let name = repo::find_player_name(&mut tx, target_id)
        .await?
        .ok_or_else(|| AppError::NotFound("resource not found".into()))?;
    let current: Vec<String> = repo::current_roles(&mut tx, target_id).await?;
    let dropping_admin =
        current.iter().any(|r| r == Role::Admin.as_str()) && !wanted.contains(&Role::Admin);
    if dropping_admin && repo::admins_remaining_without(&mut tx, target_id).await? == 0 {
        return Err(AppError::Conflict(
            "cannot remove the last administrator".into(),
        ));
    }
    apply_diff(&mut tx, actor_id, target_id, &current, wanted).await?;
    let keys: Vec<&str> = wanted.iter().map(|r| r.as_str()).collect();
    let details = (!keys.is_empty()).then(|| keys.join(","));
    audit::record(
        &mut *tx,
        Some(actor_id),
        "role.assign",
        Some(target_id),
        details.as_deref(),
    )
    .await?;
    let view = build_views(
        &mut tx,
        vec![Candidate {
            id: i64::from(target_id),
            name,
        }],
    )
    .await?
    .pop()
    .ok_or_else(|| AppError::Internal("assignment view missing".into()))?;
    tx.commit().await?;
    Ok(view)
}

// Only the delta is written so granted_by/granted_at of untouched roles keep their history.
async fn apply_diff(
    conn: &mut MySqlConnection,
    actor_id: i32,
    target_id: i32,
    current: &[String],
    wanted: &[Role],
) -> Result<(), sqlx::Error> {
    for key in current {
        if !wanted.iter().any(|r| r.as_str() == key) {
            repo::delete_role(conn, target_id, key).await?;
        }
    }
    for role in wanted {
        if !current.iter().any(|k| k == role.as_str()) {
            repo::insert_role(conn, target_id, role.as_str(), actor_id).await?;
        }
    }
    Ok(())
}

/// Effective roles and permissions (explicit plus legacy-implicit) for a whole page of players
/// in two queries, so callers never loop per player.
pub async fn effective_for(
    conn: &mut MySqlConnection,
    ids: &[i32],
) -> Result<HashMap<i32, Effective>, sqlx::Error> {
    let mut explicit: HashMap<i32, Vec<Role>> = HashMap::new();
    for (id, key) in repo::explicit_roles(conn, ids).await? {
        // A stored role this build no longer knows grants nothing.
        explicit.entry(id).or_default().extend(Role::parse(&key));
    }
    let mut flags: HashMap<i32, LegacyFlags> = HashMap::new();
    for r in repo::legacy_flags(conn, ids).await? {
        flags.insert(
            r.player_id,
            LegacyFlags {
                admin_full: r.admin_full > 0,
                admin_ban: r.admin_ban > 0,
                mod_full: r.mod_full > 0,
            },
        );
    }
    Ok(ids
        .iter()
        .map(|id| {
            let roles = explicit.remove(id).unwrap_or_default();
            let legacy = flags.get(id).copied().unwrap_or_default();
            (*id, effective(&roles, legacy))
        })
        .collect())
}
