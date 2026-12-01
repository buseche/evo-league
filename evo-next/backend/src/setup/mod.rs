//! First-run wizard: system checks plus creation of the super admin, guarded by a one-time
//! token that lives only in memory and in the startup log.
pub mod checks;
mod checks_env;
mod repo;
mod routes;
mod security;
pub mod service;
pub mod state;
pub mod token;
mod views;

pub use routes::router;
pub use security::router as security_router;

use crate::error::AppError;

/// Generates and announces the token when the wizard is needed; no token otherwise.
pub async fn init(app: &crate::state::AppState) -> Result<(), AppError> {
    app.setup_token.clear();
    if !state::setup_required(&app.pool).await? {
        return Ok(());
    }
    let token = token::generate()
        .map_err(|e| AppError::Internal(format!("setup token rng failed: {e}")))?;
    announce(&token);
    app.setup_token.set(token);
    Ok(())
}

/// The only place the token is ever written to a log.
pub fn announce(token: &str) {
    tracing::warn!(
        "\n==================== EVO NEXT FIRST-RUN SETUP ====================\n\
         The site has no administrator yet. Open /setup in your browser and\n\
         enter this setup token (it changes on every restart):\n\n\
         \x20   SETUP TOKEN: {token}\n\n\
         ==================================================================="
    );
}
