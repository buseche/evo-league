use std::sync::Arc;

use sqlx::MySqlPool;

use crate::auth::limiter::LoginLimiter;
use crate::config::Config;
use crate::emblems::EmblemRuntime;
use crate::server::restart::RestartGate;
use crate::setup::token::SetupToken;

#[derive(Clone)]
pub struct AppState {
    pub pool: MySqlPool,
    pub config: Arc<Config>,
    pub login_limiter: Arc<LoginLimiter>,
    pub restart_gate: Arc<RestartGate>,
    pub setup_token: Arc<SetupToken>,
    pub emblems: Arc<EmblemRuntime>,
}

impl AppState {
    pub fn new(pool: MySqlPool, config: Config) -> Self {
        Self {
            pool,
            config: Arc::new(config),
            login_limiter: Arc::new(LoginLimiter::standard()),
            restart_gate: Arc::new(RestartGate::standard()),
            setup_token: Arc::new(SetupToken::default()),
            emblems: Arc::new(EmblemRuntime::production()),
        }
    }

    /// Tests swap in a stub fetcher so nothing reaches the network.
    pub fn with_emblems(mut self, emblems: EmblemRuntime) -> Self {
        self.emblems = Arc::new(emblems);
        self
    }
}
