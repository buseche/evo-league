pub mod health;

use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::error::AppError;
use crate::state::AppState;

async fn api_not_found() -> Response {
    AppError::problem_response(StatusCode::NOT_FOUND, "resource not found")
}

pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        .nest("/auth", crate::auth::router())
        .nest(
            "/me",
            crate::players::router()
                .merge(crate::tournaments::me_router())
                .merge(crate::profiles::me_router()),
        )
        .merge(crate::profiles::public_router())
        .nest("/tournaments", crate::tournaments::router())
        .nest("/server", crate::server::router())
        .nest("/setup", crate::setup::router())
        .nest("/branding", crate::branding::public_router())
        .nest("/guide", crate::guide::public_router())
        .nest("/patches", crate::emblems::public_router())
        .nest(
            "/admin",
            crate::tournaments::admin_routes::router()
                .merge(crate::patches::router())
                .merge(crate::emblems::admin_router())
                .merge(crate::lobbies::router())
                .merge(crate::branding::admin_router())
                .merge(crate::guide::admin_router())
                .merge(crate::access::router())
                .merge(crate::members::router())
                .merge(crate::setup::security_router()),
        )
        .fallback(api_not_found)
}

pub fn build_router(state: AppState) -> Router {
    let static_dir = state.config.static_dir.clone();
    // Non-/api paths that miss a static file get index.html so the SPA router can resolve them.
    let spa = ServeDir::new(&static_dir).fallback(ServeFile::new(static_dir.join("index.html")));
    Router::new()
        .nest("/api", api_router())
        .fallback_service(spa)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
