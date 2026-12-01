//! Completion of the wizard and neutralization of the stock account. Both run under a MySQL
//! named lock because the legacy player table is MyISAM (no transactions, no row locks).
use sqlx::MySqlPool;

use super::repo::{self, SetupLock};
use super::{checks, state};
use crate::audit;
use crate::auth::limiter::now_secs;
use crate::auth::repo as auth_repo;
use crate::auth::{hash6, service as auth_service};
use crate::error::AppError;
use crate::state::AppState;
use md5::{Digest, Md5};

/// Validated, ready-to-insert registration data. `serial` carries (serial6, hash6) or the
/// legacy empty defaults, the same state the stock Admin has.
pub struct Prepared {
    pub name: String,
    pub password: String,
    pub serial6: String,
    pub hash6: String,
}

pub fn prepare(
    name: String,
    password: String,
    serial: Option<String>,
) -> Result<Prepared, AppError> {
    auth_service::validate_name(&name)?;
    auth_service::validate_password(&password)?;
    let (serial6, hash6) = match serial.as_deref().filter(|s| !s.trim().is_empty()) {
        None => (String::new(), String::new()),
        Some(raw) => {
            let serial6 =
                hash6::normalize_serial(raw).map_err(|e| AppError::Unprocessable(e.to_string()))?;
            let hash = hash6::compute_hash6(&serial6, &name, &password)
                .map_err(|e| AppError::Unprocessable(e.to_string()))?;
            (serial6, hash)
        }
    };
    Ok(Prepared {
        name,
        password,
        serial6,
        hash6,
    })
}

async fn with_lock<T, F>(pool: &MySqlPool, f: F) -> Result<T, AppError>
where
    F: std::future::Future<Output = Result<T, AppError>>,
{
    let lock = SetupLock::acquire(pool)
        .await?
        .ok_or_else(|| AppError::Conflict("another setup operation is in progress".into()))?;
    let res = f.await;
    lock.release().await;
    res
}

/// Creates the super admin and closes the wizard; returns the new player id.
pub async fn complete(app: &AppState, p: Prepared, ip: String) -> Result<i32, AppError> {
    if checks::critical_failed(&checks::run_critical(&app.pool).await) {
        return Err(AppError::Conflict("checks failed".into()));
    }
    let pwd = auth_service::hash_password_async(p.password.clone()).await?;
    let id = with_lock(&app.pool, complete_locked(&app.pool, &p, &pwd, ip)).await?;
    app.setup_token.clear();
    Ok(id)
}

async fn complete_locked(
    pool: &MySqlPool,
    p: &Prepared,
    pwd: &[u8],
    ip: String,
) -> Result<i32, AppError> {
    // Re-checked under the lock: the loser of a race finds the marker and gets 404.
    if !state::setup_required(pool).await? {
        return Err(AppError::NotFound("resource not found".into()));
    }
    ensure_free(pool, p).await?;
    let stock_active = state::default_admin_active(pool).await?;
    let id = insert_admin_player(pool, p, pwd, ip).await?;
    if let Err(e) = finish(pool, id).await {
        if let Err(c) = repo::delete_player(pool, id).await {
            tracing::error!(error = %c, "could not roll back the setup admin");
        }
        return Err(e);
    }
    if stock_active {
        disable_stock(pool, Some(id), "setup.default_admin_disabled").await;
    }
    Ok(id)
}

async fn ensure_free(pool: &MySqlPool, p: &Prepared) -> Result<(), AppError> {
    if auth_repo::find_player_by_name(pool, &p.name)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("name is already registered".into()));
    }
    if !p.hash6.is_empty() && auth_repo::hash6_exists(pool, &p.hash6).await? {
        return Err(AppError::Conflict(
            "this serial is already registered for that name".into(),
        ));
    }
    Ok(())
}

async fn insert_admin_player(
    pool: &MySqlPool,
    p: &Prepared,
    pwd: &[u8],
    ip: String,
) -> Result<i32, AppError> {
    let joindate = now_secs() as i64;
    let signup = hex::encode(Md5::digest(format!("{joindate}{}", p.name)));
    let new = auth_repo::NewPlayer {
        name: &p.name,
        pwd,
        approved: "yes",
        joindate,
        email: "n/a",
        ip: &ip,
        serial6: &p.serial6,
        hash6: &p.hash6,
        signup: &signup,
    };
    match auth_repo::insert_player(pool, &new).await {
        Ok(id) => Ok(id),
        Err(e) if auth_repo::is_unique_violation(&e) => {
            Err(AppError::Conflict("name is already registered".into()))
        }
        Err(e) => Err(e.into()),
    }
}

/// Role, audit entry and marker commit together; the marker is the last write of the tx.
async fn finish(pool: &MySqlPool, id: i32) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    repo::grant_admin(&mut tx, id).await?;
    audit::record(&mut *tx, Some(id), "setup.complete", Some(id), None).await?;
    repo::insert_marker(&mut tx, Some(id)).await?;
    tx.commit().await?;
    Ok(())
}

/// Best effort after the admin exists: failing here must not undo a finished setup, and the
/// security panel still offers to disable the account.
async fn disable_stock(pool: &MySqlPool, actor: Option<i32>, action: &str) {
    let done = repo::disable_stock_account(pool).await;
    let logged = match &done {
        Ok(()) => audit::record(pool, actor, action, Some(repo::STOCK_PLAYER_ID), None).await,
        Err(_) => Ok(()),
    };
    if let Err(e) = done.and(logged) {
        tracing::error!(error = %e, "could not disable the default administrator account");
    }
}

/// Security panel action; never allowed to leave the system without another administrator.
pub async fn disable_default_admin(pool: &MySqlPool, actor: i32) -> Result<(), AppError> {
    with_lock(pool, async {
        if !state::default_admin_active(pool).await? {
            return Err(AppError::Conflict(
                "default administrator is not active".into(),
            ));
        }
        if repo::count_admins_excluding(pool, Some(repo::STOCK_PLAYER_ID)).await? == 0 {
            return Err(AppError::Conflict("no other administrator".into()));
        }
        repo::disable_stock_account(pool).await?;
        audit::record(
            pool,
            Some(actor),
            "security.default_admin_disabled",
            Some(repo::STOCK_PLAYER_ID),
            None,
        )
        .await?;
        Ok(())
    })
    .await
}
