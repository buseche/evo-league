use std::time::Duration;

use sqlx::mysql::MySqlPoolOptions;
use sqlx::MySqlPool;

use crate::error::AppError;

pub async fn connect(database_url: &str) -> Result<MySqlPool, sqlx::Error> {
    MySqlPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
}

pub async fn migrate(pool: &MySqlPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

/// MySQL 1213 (deadlock victim) and 1205 (lock wait timeout): the transaction was rolled back
/// and is safe to run again.
pub fn is_contention(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .and_then(|d| d.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .is_some_and(|d| matches!(d.number(), 1213 | 1205))
}

const CONTENTION_ATTEMPTS: u32 = 5;

/// Runs a whole transaction, retrying it with a short backoff while it keeps losing to
/// concurrent transactions. `op` must open its own transaction on every call.
pub async fn retry_contended<T, F, Fut>(mut op: F) -> Result<T, AppError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, AppError>>,
{
    let mut attempt = 1;
    loop {
        match op().await {
            Err(AppError::Contended) if attempt < CONTENTION_ATTEMPTS => {
                tokio::time::sleep(Duration::from_millis(15 * u64::from(attempt))).await;
                attempt += 1;
            }
            other => return other,
        }
    }
}
