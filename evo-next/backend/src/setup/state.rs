//! Wizard state, computed on every call so upgrades and seeded dev databases never show it.
use sqlx::MySqlPool;

use super::repo;
use crate::auth::service;
use crate::error::AppError;

const STOCK_PASSWORD: &str = "changeme";

/// The stock legacy account is still enabled with its published password.
pub async fn default_admin_active(pool: &MySqlPool) -> Result<bool, AppError> {
    let Some(hash) = repo::stock_password_hash(pool).await? else {
        return Ok(false);
    };
    service::verify_password_async(STOCK_PASSWORD.to_string(), hash).await
}

/// An approved administrator other than the stock account while that one is still default.
pub async fn real_admin_exists(pool: &MySqlPool) -> Result<bool, AppError> {
    let exclude = default_admin_active(pool)
        .await?
        .then_some(repo::STOCK_PLAYER_ID);
    Ok(repo::count_admins_excluding(pool, exclude).await? > 0)
}

pub async fn setup_required(pool: &MySqlPool) -> Result<bool, AppError> {
    if repo::marker_exists(pool).await? {
        return Ok(false);
    }
    if real_admin_exists(pool).await? {
        let mut conn = pool.acquire().await?;
        if let Err(e) = repo::insert_marker(&mut conn, None).await {
            // Not fatal: the answer is still "not required" and the next call retries.
            tracing::warn!(error = %e, "could not persist the setup marker");
        }
        return Ok(false);
    }
    Ok(true)
}
