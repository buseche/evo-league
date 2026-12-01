use std::sync::Arc;

use sqlx::MySqlPool;

use crate::auth::limiter::LoginLimiter;
use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub pool: MySqlPool,
    pub config: Arc<Config>,
    pub login_limiter: Arc<LoginLimiter>,
}

impl AppState {
    pub fn new(pool: MySqlPool, config: Config) -> Self {
        Self {
            pool,
            config: Arc::new(config),
            login_limiter: Arc::new(LoginLimiter::standard()),
        }
    }
}
