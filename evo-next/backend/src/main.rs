use evo_next::config::Config;
use evo_next::db;
use evo_next::routes::build_router;
use evo_next::state::AppState;
use tokio::signal;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    if let Err(e) = run().await {
        tracing::error!("fatal: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let pool = db::connect(&config.database_url).await?;
    db::migrate(&pool).await?;

    if config
        .sixserver_admin
        .as_ref()
        .is_some_and(|a| a.tls_insecure)
    {
        tracing::warn!(
            "SIXSERVER_ADMIN_TLS_INSECURE is on: the game server certificate is not verified"
        );
    }
    let addr = config.bind_addr;
    evo_next::auth::spawn_session_cleanup(pool.clone());
    evo_next::tournaments::linker::spawn_linker(pool.clone(), config.linker_interval_secs);
    evo_next::members::expiry::spawn_expiry(pool.clone(), config.ban_expiry_interval_secs);
    let state = AppState::new(pool, config);
    evo_next::setup::init(&state).await?;
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("listening on {addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = signal::unix::signal(signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
}
