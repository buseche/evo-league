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

/// MySQL 1213 (deadlock victim) or 1205 (lock wait timeout), if that is what `e` is.
pub fn contention_code(e: &sqlx::Error) -> Option<u16> {
    e.as_database_error()
        .and_then(|d| d.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .map(|d| d.number())
        .filter(|n| matches!(n, 1213 | 1205))
}

const CONTENTION_ATTEMPTS: u32 = 5;

/// Runs a whole transaction, retrying it with a short backoff while it keeps being a deadlock
/// victim (1205 is not retried: each one already cost a full lock wait). `op` must open its own transaction on every call.
pub async fn retry_contended<T, F, Fut>(mut op: F) -> Result<T, AppError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, AppError>>,
{
    let mut attempt = 1;
    loop {
        match op().await {
            Err(AppError::Deadlocked) if attempt < CONTENTION_ATTEMPTS => {
                tokio::time::sleep(Duration::from_millis(15 * u64::from(attempt))).await;
                attempt += 1;
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    async fn run_with(err: fn() -> AppError) -> (Result<(), AppError>, u32) {
        let calls = AtomicU32::new(0);
        let out = retry_contended(|| {
            calls.fetch_add(1, Ordering::SeqCst);
            async { Err::<(), _>(err()) }
        })
        .await;
        (out, calls.load(Ordering::SeqCst))
    }

    #[tokio::test]
    async fn a_lock_wait_timeout_is_not_retried() {
        let (out, calls) = run_with(|| AppError::Contended).await;
        assert!(matches!(out, Err(AppError::Contended)));
        assert_eq!(calls, 1);
    }

    #[tokio::test]
    async fn a_deadlock_is_retried_up_to_the_attempt_limit() {
        let (out, calls) = run_with(|| AppError::Deadlocked).await;
        assert!(matches!(out, Err(AppError::Deadlocked)));
        assert_eq!(calls, CONTENTION_ATTEMPTS);
    }
}
