//! System checks shown by the wizard. Details are short fixed Spanish text: never secrets and
//! never raw driver errors (those only reach the server log).
use serde::Serialize;
use sqlx::MySqlPool;

use super::{checks_env, state};
use crate::state::AppState;

pub const CRITICAL: [&str; 3] = ["database", "schema", "migrations"];
const REQUIRED_TABLES: [&str; 7] = [
    "weblm_players",
    "weblm_admin",
    "weblm_playerstatus",
    "six_profiles",
    "six_matches",
    "six_matches_played",
    "six_stats",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub key: &'static str,
    pub label: &'static str,
    pub status: Status,
    pub detail: String,
}

pub fn check(key: &'static str, label: &'static str, status: Status, detail: &str) -> Check {
    Check {
        key,
        label,
        status,
        detail: detail.to_string(),
    }
}

fn unreadable(key: &'static str, label: &'static str, e: &sqlx::Error) -> Check {
    tracing::warn!(error = %e, check = key, "setup check query failed");
    check(
        key,
        label,
        Status::Fail,
        "No se pudo consultar la base de datos",
    )
}

pub fn can_continue(checks: &[Check]) -> bool {
    checks.iter().all(|c| c.status != Status::Fail)
}

pub fn critical_failed(checks: &[Check]) -> bool {
    checks
        .iter()
        .any(|c| CRITICAL.contains(&c.key) && c.status == Status::Fail)
}

pub async fn run_all(app: &AppState, request_https: bool) -> Vec<Check> {
    let pool = &app.pool;
    vec![
        database(pool).await,
        schema(pool).await,
        migrations(pool).await,
        sixserver_stats(pool).await,
        sixserver_running(pool).await,
        checks_env::sixserver_admin(&app.config).await,
        checks_env::sixserver_admin_password(&app.config),
        default_admin(pool).await,
        checks_env::cookies(app.config.cookie_secure, request_https),
    ]
}

/// The three checks that block completion, without the slow network probe.
pub async fn run_critical(pool: &MySqlPool) -> Vec<Check> {
    vec![
        database(pool).await,
        schema(pool).await,
        migrations(pool).await,
    ]
}

async fn database(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Base de datos";
    let version: Result<(String,), _> = sqlx::query_as("SELECT VERSION()").fetch_one(pool).await;
    match version {
        Err(e) => unreadable("database", LABEL, &e),
        Ok((v,)) if v.starts_with("5.7.") => {
            check("database", LABEL, Status::Ok, &format!("MySQL {v}"))
        }
        Ok((v,)) => check(
            "database",
            LABEL,
            Status::Warn,
            &format!(
                "MySQL {v}: Sixserver espera 5.7; en MySQL 8 la palabra reservada `rank` rompe sus consultas"
            ),
        ),
    }
}

async fn table_names(pool: &MySqlPool, pattern: &str) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT CAST(table_name AS CHAR) FROM information_schema.tables \
         WHERE table_schema = DATABASE() AND table_name LIKE ?",
    )
    .bind(pattern)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0.to_ascii_lowercase()).collect())
}

async fn schema(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Esquema de Sixserver";
    match table_names(pool, "%").await {
        Err(e) => unreadable("schema", LABEL, &e),
        Ok(present) => {
            let missing: Vec<&str> = REQUIRED_TABLES
                .into_iter()
                .filter(|t| !present.iter().any(|p| p == t))
                .collect();
            if missing.is_empty() {
                check("schema", LABEL, Status::Ok, "Tablas heredadas presentes")
            } else {
                let detail = format!("Faltan tablas: {}", missing.join(", "));
                check("schema", LABEL, Status::Fail, &detail)
            }
        }
    }
}

async fn migrations(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Migraciones";
    match table_names(pool, "evo\\_%").await {
        Err(e) => unreadable("migrations", LABEL, &e),
        Ok(t) if !t.iter().any(|n| n == "evo_setup") => {
            check("migrations", LABEL, Status::Fail, "Migraciones sin aplicar")
        }
        Ok(t) => {
            let detail = format!("{} tablas evo_ presentes", t.len());
            check("migrations", LABEL, Status::Ok, &detail)
        }
    }
}

async fn count(pool: &MySqlPool, sql: &str) -> Result<i64, sqlx::Error> {
    let (n,): (i64,) = sqlx::query_as(sql).fetch_one(pool).await?;
    Ok(n)
}

async fn sixserver_stats(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Estadisticas de Sixserver";
    match count(pool, "SELECT CAST(COUNT(*) AS SIGNED) FROM six_stats").await {
        Ok(0) => check(
            "sixserver_stats",
            LABEL,
            Status::Warn,
            "six_stats esta vacia",
        ),
        Ok(_) => check(
            "sixserver_stats",
            LABEL,
            Status::Ok,
            "Sixserver ha escrito estadisticas",
        ),
        Err(e) => {
            tracing::warn!(error = %e, "setup check query failed");
            check(
                "sixserver_stats",
                LABEL,
                Status::Warn,
                "No se pudo leer six_stats",
            )
        }
    }
}

async fn sixserver_running(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Sixserver en marcha";
    let sql = "SELECT CAST(COUNT(*) AS SIGNED) FROM evo_lobbies_active";
    match count(pool, sql).await {
        Ok(n) if n > 0 => check(
            "sixserver_running",
            LABEL,
            Status::Ok,
            "Sixserver reporto sus lobbies",
        ),
        Ok(_) => check(
            "sixserver_running",
            LABEL,
            Status::Warn,
            "Sixserver todavia no ha reportado sus lobbies",
        ),
        Err(e) => {
            tracing::warn!(error = %e, "setup check query failed");
            check(
                "sixserver_running",
                LABEL,
                Status::Warn,
                "No se pudo leer los lobbies activos",
            )
        }
    }
}

async fn default_admin(pool: &MySqlPool) -> Check {
    const LABEL: &str = "Cuenta Admin por defecto";
    match state::default_admin_active(pool).await {
        Ok(true) => check(
            "default_admin",
            LABEL,
            Status::Warn,
            "La cuenta Admin por defecto se desactivara al terminar",
        ),
        Ok(false) => check(
            "default_admin",
            LABEL,
            Status::Ok,
            "La cuenta por defecto no esta activa",
        ),
        Err(_) => check(
            "default_admin",
            LABEL,
            Status::Warn,
            "No se pudo comprobar la cuenta",
        ),
    }
}
