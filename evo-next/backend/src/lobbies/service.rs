//! Lobby use cases. Every write runs in one transaction that first locks the whole (tiny)
//! table, so the 20-lobby cap, name uniqueness and the keep-one-lobby rule hold under
//! concurrent admins.
use sqlx::{MySqlPool, Transaction};

use super::input::{validate_order, LobbyInput};
use super::repo::{self, LobbyRow};
use super::views::{is_pending, LobbiesView, LobbyView, RestartView};
use crate::error::AppError;
use crate::server::{repo as server_repo, restart};
use crate::state::AppState;

pub const MAX_LOBBIES: usize = 20;

type Tx<'a> = Transaction<'a, sqlx::MySql>;

fn db_err(e: sqlx::Error) -> AppError {
    let unique = e
        .as_database_error()
        .is_some_and(|d| d.is_unique_violation());
    if unique || is_lock_failure(&e) {
        return AppError::Conflict("the lobby list changed concurrently, retry".into());
    }
    e.into()
}

/// Deadlock (1213) and lock wait timeout (1205) both mean another admin write got there first.
fn is_lock_failure(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .and_then(|d| d.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .is_some_and(|m| matches!(m.number(), 1213 | 1205))
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn lobby_not_found() -> AppError {
    AppError::NotFound("lobby not found".into())
}

pub async fn overview(state: &AppState) -> Result<LobbiesView, AppError> {
    let mut conn = state.pool.acquire().await?;
    let lobbies = repo::list_lobbies(&mut conn).await?;
    let running = repo::list_active(&mut conn).await?;
    Ok(LobbiesView {
        pending: is_pending(&lobbies, &running),
        running_started_at: running.iter().map(|r| r.started_at.clone()).max(),
        running: running.iter().map(Into::into).collect(),
        lobbies: lobbies.into_iter().map(Into::into).collect(),
        restart_configured: state.config.sixserver_admin.is_some(),
    })
}

fn ensure_free_name(rows: &[LobbyRow], name: &str, except: Option<i64>) -> Result<(), AppError> {
    if rows
        .iter()
        .any(|r| Some(r.id) != except && same_name(&r.name, name))
    {
        return Err(AppError::Conflict(
            "a lobby with that name already exists".into(),
        ));
    }
    Ok(())
}

pub async fn create(pool: &MySqlPool, input: LobbyInput) -> Result<LobbyView, AppError> {
    let mut tx = pool.begin().await.map_err(db_err)?;
    let rows = repo::lock_lobbies(&mut tx).await.map_err(db_err)?;
    if rows.len() >= MAX_LOBBIES {
        return Err(AppError::Conflict("at most 20 lobbies are allowed".into()));
    }
    ensure_free_name(&rows, &input.name, None)?;
    let position = rows.iter().map(|r| r.position + 1).max().unwrap_or(0);
    let id = repo::insert_lobby(&mut tx, &input, position)
        .await
        .map_err(db_err)?;
    let view = fetch_one(&mut tx, id).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(view)
}

async fn fetch_one(tx: &mut Tx<'_>, id: i64) -> Result<LobbyView, AppError> {
    let rows = repo::list_lobbies(tx).await?;
    rows.into_iter()
        .find(|r| r.id == id)
        .map(Into::into)
        .ok_or_else(lobby_not_found)
}

pub async fn update(pool: &MySqlPool, id: i64, input: LobbyInput) -> Result<LobbyView, AppError> {
    let mut tx = pool.begin().await.map_err(db_err)?;
    let rows = repo::lock_lobbies(&mut tx).await.map_err(db_err)?;
    if !rows.iter().any(|r| r.id == id) {
        return Err(lobby_not_found());
    }
    ensure_free_name(&rows, &input.name, Some(id))?;
    repo::update_lobby(&mut tx, id, &input)
        .await
        .map_err(db_err)?;
    let view = fetch_one(&mut tx, id).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(view)
}

pub async fn delete(pool: &MySqlPool, id: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await.map_err(db_err)?;
    let rows = repo::lock_lobbies(&mut tx).await.map_err(db_err)?;
    if !rows.iter().any(|r| r.id == id) {
        return Err(lobby_not_found());
    }
    // An empty table would make Sixserver silently fall back to the yaml.
    if rows.len() == 1 {
        return Err(AppError::Conflict(
            "the last lobby cannot be deleted".into(),
        ));
    }
    repo::delete_lobby(&mut tx, id).await.map_err(db_err)?;
    let rest: Vec<i64> = rows.iter().map(|r| r.id).filter(|i| *i != id).collect();
    repo::write_positions(&mut tx, &rest)
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(())
}

pub async fn reorder(pool: &MySqlPool, ids: &[i64]) -> Result<(), AppError> {
    let mut tx = pool.begin().await.map_err(db_err)?;
    let rows = repo::lock_lobbies(&mut tx).await.map_err(db_err)?;
    let current: Vec<i64> = rows.iter().map(|r| r.id).collect();
    validate_order(&current, ids)?;
    repo::write_positions(&mut tx, ids).await.map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(())
}

pub async fn import_running(pool: &MySqlPool) -> Result<(), AppError> {
    let mut tx = pool.begin().await.map_err(db_err)?;
    if !repo::lock_lobbies(&mut tx)
        .await
        .map_err(db_err)?
        .is_empty()
    {
        return Err(AppError::Conflict("lobbies are already configured".into()));
    }
    if repo::list_active(&mut tx).await?.is_empty() {
        return Err(AppError::Conflict("nothing running to import".into()));
    }
    repo::copy_active_into_lobbies(&mut tx)
        .await
        .map_err(db_err)?;
    let ids: Vec<i64> = repo::list_lobbies(&mut tx)
        .await?
        .iter()
        .map(|r| r.id)
        .collect();
    repo::write_positions(&mut tx, &ids).await.map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(())
}

/// Asks Sixserver to exit so Docker restarts it with the stored lobbies. The online count is
/// read first so the UI can report how many players the restart will drop.
pub async fn restart(state: &AppState) -> Result<RestartView, AppError> {
    let admin = state
        .config
        .sixserver_admin
        .as_ref()
        .ok_or_else(|| AppError::NotImplemented("restart is not configured".into()))?;
    let online_users = server_repo::find_stats(&state.pool)
        .await?
        .map_or(0, |s| s.online_users.max(0));
    if !state.restart_gate.try_acquire() {
        return Err(AppError::Conflict("restart already requested".into()));
    }
    if let Err(e) = restart::request_restart(admin).await {
        state.restart_gate.release();
        tracing::warn!(error = ?e, "game server restart failed");
        return Err(AppError::BadGateway(
            "game server admin API unreachable".into(),
        ));
    }
    tracing::info!(online_users, "game server restart requested");
    Ok(RestartView {
        accepted: true,
        online_users,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_compare_case_insensitively() {
        assert!(same_name("Pro League", "pro league"));
        assert!(!same_name("Pro", "Pro2"));
    }
}
