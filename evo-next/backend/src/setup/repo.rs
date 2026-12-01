//! SQL for the wizard state. Takes bare connections where it must share a transaction or the
//! advisory-lock connection; plain pool queries otherwise.
use sqlx::{MySqlConnection, MySqlPool};

pub const STOCK_PLAYER_ID: i32 = 1;
pub const STOCK_NAME: &str = "Admin";
pub const STOCK_REJECT_REASON: &str = "Cuenta por defecto desactivada";
const LOCK_NAME: &str = "evo_setup";
const LOCK_WAIT_SECS: i32 = 10;

/// A missing table counts as "no marker": the migrations check reports it and blocks completion.
pub async fn marker_exists(pool: &MySqlPool) -> Result<bool, sqlx::Error> {
    let row: Result<Option<(i8,)>, _> = sqlx::query_as("SELECT id FROM evo_setup WHERE id = 1")
        .fetch_optional(pool)
        .await;
    match row {
        Ok(r) => Ok(r.is_some()),
        Err(e) if e.as_database_error().and_then(|d| d.code()).as_deref() == Some("42S02") => {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// IGNORE: the lazy path and a concurrent completion may both try to write it.
pub async fn insert_marker(
    conn: &mut MySqlConnection,
    completed_by: Option<i32>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT IGNORE INTO evo_setup (id, completed_at, completed_by) \
         VALUES (1, UTC_TIMESTAMP(), ?)",
    )
    .bind(completed_by)
    .execute(conn)
    .await?;
    Ok(())
}

/// Stored hash of the stock account while it still looks untouched (name, id and approval).
pub async fn stock_password_hash(pool: &MySqlPool) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let row: Option<(Vec<u8>,)> = sqlx::query_as(
        "SELECT pwd FROM weblm_players WHERE player_id = ? AND name = ? AND approved = 'yes'",
    )
    .bind(STOCK_PLAYER_ID)
    .bind(STOCK_NAME)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| r.0))
}

/// Approved administrators (explicit role or legacy admin_full), skipping `exclude_id`.
pub async fn count_admins_excluding(
    pool: &MySqlPool,
    exclude_id: Option<i32>,
) -> Result<i64, sqlx::Error> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_players p \
         WHERE p.approved = 'yes' AND p.player_id <> ? AND ( \
           EXISTS(SELECT 1 FROM evo_user_roles r WHERE r.player_id = p.player_id AND r.role = 'admin') \
           OR EXISTS(SELECT 1 FROM weblm_admin a WHERE a.player_id = p.player_id AND a.admin_full = 'yes'))",
    )
    .bind(exclude_id.unwrap_or(0))
    .fetch_one(pool)
    .await?;
    Ok(n)
}

pub async fn disable_stock_account(pool: &MySqlPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE weblm_players SET approved = 'no', rejected = 1, rejectReason = ? \
         WHERE player_id = ?",
    )
    .bind(STOCK_REJECT_REASON)
    .bind(STOCK_PLAYER_ID)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM evo_sessions WHERE player_id = ?")
        .bind(STOCK_PLAYER_ID)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn grant_admin(conn: &mut MySqlConnection, player_id: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_user_roles (player_id, role, granted_by, granted_at) \
         VALUES (?, 'admin', NULL, UTC_TIMESTAMP())",
    )
    .bind(player_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Compensation when completion fails after the player row exists.
pub async fn delete_player(pool: &MySqlPool, player_id: i32) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_user_roles WHERE player_id = ?")
        .bind(player_id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM weblm_players WHERE player_id = ?")
        .bind(player_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// MySQL named lock on a dedicated connection: serialises completion even though the legacy
/// player table is MyISAM and cannot take row locks.
pub struct SetupLock {
    conn: sqlx::pool::PoolConnection<sqlx::MySql>,
}

impl SetupLock {
    /// None when another completion holds the lock past the wait window.
    pub async fn acquire(pool: &MySqlPool) -> Result<Option<Self>, sqlx::Error> {
        let mut conn = pool.acquire().await?;
        let (got,): (Option<i64>,) = sqlx::query_as("SELECT GET_LOCK(?, ?)")
            .bind(LOCK_NAME)
            .bind(LOCK_WAIT_SECS)
            .fetch_one(&mut *conn)
            .await?;
        Ok((got == Some(1)).then_some(Self { conn }))
    }

    /// Never skip this: a pooled connection would otherwise keep the lock for its lifetime.
    pub async fn release(mut self) {
        let freed = sqlx::query("SELECT RELEASE_LOCK(?)")
            .bind(LOCK_NAME)
            .execute(&mut *self.conn)
            .await;
        if freed.is_err() {
            tracing::warn!("could not release the setup lock; closing its connection");
            let _ = sqlx::Connection::close(self.conn.detach()).await;
        }
    }
}
