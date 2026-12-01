//! Queries over evo_user_roles and the read-only legacy weblm_admin flags. Everything takes a
//! bare connection so it runs on a pooled connection or inside the assignment transaction.
use sqlx::{MySqlConnection, QueryBuilder};

#[derive(Debug, sqlx::FromRow)]
pub struct Candidate {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct LegacyRow {
    pub player_id: i32,
    pub admin_full: i64,
    pub admin_ban: i64,
    pub mod_full: i64,
}

const HAS_ROLE_OR_FLAG: &str = "\
    (EXISTS(SELECT 1 FROM evo_user_roles r WHERE r.player_id = p.player_id) \
     OR EXISTS(SELECT 1 FROM weblm_admin a WHERE a.player_id = p.player_id \
        AND (a.admin_full = 'yes' OR a.admin_ban = 'yes' OR a.mod_full = 'yes')))";

/// Without a pattern: players that already hold any role or legacy flag. With one: approved
/// players matching by name, so a role can be granted to someone who has none yet.
pub async fn candidates(
    conn: &mut MySqlConnection,
    cursor: Option<i64>,
    limit: i64,
    pattern: Option<&str>,
) -> Result<Vec<Candidate>, sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "SELECT CAST(p.player_id AS SIGNED) AS id, p.name AS name FROM weblm_players p WHERE ",
    );
    match pattern {
        Some(pat) => {
            qb.push("p.approved = 'yes' AND p.name LIKE ")
                .push_bind(pat.to_string());
        }
        None => {
            qb.push(HAS_ROLE_OR_FLAG);
        }
    }
    if let Some(c) = cursor {
        qb.push(" AND p.player_id > ").push_bind(c);
    }
    qb.push(" ORDER BY p.player_id LIMIT ").push_bind(limit);
    qb.build_query_as().fetch_all(conn).await
}

pub async fn explicit_roles(
    conn: &mut MySqlConnection,
    ids: &[i32],
) -> Result<Vec<(i32, String)>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb =
        QueryBuilder::new("SELECT player_id, role FROM evo_user_roles WHERE player_id IN (");
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
    qb.push(")");
    qb.build_query_as().fetch_all(conn).await
}

pub async fn legacy_flags(
    conn: &mut MySqlConnection,
    ids: &[i32],
) -> Result<Vec<LegacyRow>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = QueryBuilder::new(
        "SELECT player_id, CAST(MAX(admin_full = 'yes') AS SIGNED) AS admin_full, \
         CAST(MAX(admin_ban = 'yes') AS SIGNED) AS admin_ban, \
         CAST(MAX(mod_full = 'yes') AS SIGNED) AS mod_full \
         FROM weblm_admin WHERE player_id IN (",
    );
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
    qb.push(") GROUP BY player_id");
    qb.build_query_as().fetch_all(conn).await
}

pub async fn find_player_name(
    conn: &mut MySqlConnection,
    id: i32,
) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT name FROM weblm_players WHERE player_id = ?")
            .bind(id)
            .fetch_optional(conn)
            .await?;
    Ok(row.map(|r| r.0))
}

/// Locks every admin-role row so two concurrent demotions cannot both pass the last-admin check.
pub async fn lock_admin_roles(conn: &mut MySqlConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT player_id FROM evo_user_roles WHERE role = 'admin' FOR UPDATE")
        .fetch_all(conn)
        .await?;
    Ok(())
}

pub async fn current_roles(
    conn: &mut MySqlConnection,
    id: i32,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT role FROM evo_user_roles WHERE player_id = ?")
            .bind(id)
            .fetch_all(conn)
            .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Approved administrators that remain if `target` loses its explicit admin role: legacy
/// admin_full rows (target included, the flag is untouched) plus other explicit admins.
pub async fn admins_remaining_without(
    conn: &mut MySqlConnection,
    target: i32,
) -> Result<i64, sqlx::Error> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_players p WHERE p.approved = 'yes' AND ( \
         EXISTS(SELECT 1 FROM weblm_admin a WHERE a.player_id = p.player_id AND a.admin_full = 'yes') \
         OR (p.player_id <> ? AND EXISTS(SELECT 1 FROM evo_user_roles r \
             WHERE r.player_id = p.player_id AND r.role = 'admin')))",
    )
    .bind(target)
    .fetch_one(conn)
    .await?;
    Ok(n)
}

pub async fn delete_role(
    conn: &mut MySqlConnection,
    id: i32,
    role: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_user_roles WHERE player_id = ? AND role = ?")
        .bind(id)
        .bind(role)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn insert_role(
    conn: &mut MySqlConnection,
    id: i32,
    role: &str,
    granted_by: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_user_roles (player_id, role, granted_by, granted_at) \
         VALUES (?, ?, ?, UTC_TIMESTAMP())",
    )
    .bind(id)
    .bind(role)
    .bind(granted_by)
    .execute(conn)
    .await?;
    Ok(())
}
