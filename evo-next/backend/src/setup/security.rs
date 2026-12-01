//! Security panel for existing deployments, mounted under /api/admin (roles.manage).
use axum::extract::State;
use axum::routing::{get, post};
use axum::Router;

use super::views::{DisabledView, SecurityView};
use super::{checks_env, service, state};
use crate::auth::guard::{Perm, RolesManage};
use crate::envelope::ApiResponse;
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/security", get(overview)).route(
        "/security/disable-default-admin",
        post(disable_default_admin),
    )
}

async fn overview(
    _perm: Perm<RolesManage>,
    State(app): State<AppState>,
) -> Result<ApiResponse<SecurityView>, AppError> {
    let weak = app
        .config
        .sixserver_admin
        .as_ref()
        .is_some_and(|a| checks_env::is_weak_admin_password(&a.password));
    Ok(ApiResponse::new(SecurityView {
        default_admin_active: state::default_admin_active(&app.pool).await?,
        sixserver_admin_password_default: weak,
    }))
}

async fn disable_default_admin(
    perm: Perm<RolesManage>,
    State(app): State<AppState>,
) -> Result<ApiResponse<DisabledView>, AppError> {
    service::disable_default_admin(&app.pool, perm.auth.player_id).await?;
    Ok(ApiResponse::new(DisabledView {
        default_admin_active: false,
    }))
}
