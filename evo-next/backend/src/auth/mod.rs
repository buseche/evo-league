pub mod context;
pub mod extractors;
pub mod guard;
pub mod hash6;
pub mod limiter;
pub mod permissions;
pub mod repo;
pub mod roles;
pub mod routes;
pub mod service;
pub mod session;

use std::time::Duration;

use sqlx::MySqlPool;

pub use routes::router;

const CLEANUP_INTERVAL: Duration = Duration::from_secs(600);

/// Purges expired session rows in the background; failures are logged, never fatal.
pub fn spawn_session_cleanup(pool: MySqlPool) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(CLEANUP_INTERVAL);
        loop {
            tick.tick().await;
            match repo::delete_expired_sessions(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(removed = n, "expired sessions purged"),
                Err(e) => tracing::warn!(error = %e, "session cleanup failed"),
            }
        }
    })
}
