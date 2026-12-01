//! Isolated schema for the first-run wizard: the shared test database already holds admins
//! created by other suites, so these tests get a throwaway database on the same server with
//! only the legacy tables and the stock rows (player 1 and its weblm_admin flags).
use axum::body::Body;
use axum::http::{header, Request};
use axum::Router;
use evo_next::routes::build_router;
use evo_next::state::AppState;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::MySqlPool;
use tower::ServiceExt;

use super::{build_state_at, Reply};

pub const TOKEN: &str = "TEST1-TEST2-TEST3-TEST4-TEST5-TEST6";
const LEGACY_TABLES: [&str; 7] = [
    "weblm_players",
    "weblm_admin",
    "weblm_playerstatus",
    "six_profiles",
    "six_matches",
    "six_matches_played",
    "six_stats",
];

pub struct Iso {
    pub pool: MySqlPool,
    pub state: AppState,
    pub app: Router,
    main: MySqlPool,
    db: String,
}

fn split_url(url: &str) -> (String, String) {
    let (base, rest) = url.rsplit_once('/').unwrap();
    let name = rest.split('?').next().unwrap().to_string();
    (base.to_string(), name)
}

impl Iso {
    pub async fn create() -> Option<Self> {
        Self::create_with(false, &[]).await
    }

    pub async fn create_with(secure: bool, extra: &[(&str, String)]) -> Option<Self> {
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("skipped: TEST_DATABASE_URL unset");
            return None;
        };
        let (base, main_db) = split_url(&url);
        let main = evo_next::db::connect(&url).await.unwrap();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let db = format!("evo_setup_{}", nonce % 1_000_000_000_000);
        sqlx::query(&format!("CREATE DATABASE `{db}` CHARACTER SET utf8mb4"))
            .execute(&main)
            .await
            .unwrap();
        seed_legacy(&main, &main_db, &db).await;
        let (pool, state) = build_state_at(&format!("{base}/{db}"), true, secure, extra).await;
        let app = build_router(state.clone());
        Some(Self {
            pool,
            state,
            app,
            main,
            db,
        })
    }

    pub async fn cleanup(self) {
        self.pool.close().await;
        sqlx::query(&format!("DROP DATABASE `{}`", self.db))
            .execute(&self.main)
            .await
            .unwrap();
        self.main.close().await;
    }

    pub fn arm_token(&self) {
        self.state.setup_token.set(TOKEN.to_string());
    }

    pub async fn call(&self, method: &str, uri: &str, body: Option<Value>) -> Reply {
        self.call_h(method, uri, body, &[], None).await
    }

    pub async fn call_h(
        &self,
        method: &str,
        uri: &str,
        body: Option<Value>,
        headers: &[(&str, &str)],
        cookie: Option<&str>,
    ) -> Reply {
        let mut b = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let req = match body {
            Some(v) => b
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string())),
            None => b.body(Body::empty()),
        }
        .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Reply {
            status,
            headers,
            body,
        }
    }

    pub async fn login(&self, name: &str, password: &str) -> Reply {
        let body = json!({"name": name, "password": password});
        self.call("POST", "/api/auth/login", Some(body)).await
    }

    pub async fn insert_player(&self, name: &str, password: &str, approved: &str) -> i32 {
        let pwd = evo_next::auth::service::hash_password(password).unwrap();
        let res = sqlx::query("INSERT INTO weblm_players (name, pwd, approved) VALUES (?, ?, ?)")
            .bind(name)
            .bind(pwd)
            .bind(approved)
            .execute(&self.pool)
            .await
            .unwrap();
        res.last_insert_id() as i32
    }

    pub async fn make_admin(&self, name: &str) -> (i32, String) {
        let id = self.insert_player(name, "pw-admin-1", "yes").await;
        sqlx::query("INSERT INTO evo_user_roles (player_id, role, granted_at) VALUES (?, 'admin', UTC_TIMESTAMP())")
            .bind(id)
            .execute(&self.pool)
            .await
            .unwrap();
        let r = self.login(name, "pw-admin-1").await;
        (id, r.cookie_pair())
    }

    pub async fn marker_rows(&self) -> i64 {
        let (n,): (i64,) = sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_setup")
            .fetch_one(&self.pool)
            .await
            .unwrap();
        n
    }

    pub async fn audit_count(&self, action: &str) -> i64 {
        let (n,): (i64,) =
            sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_audit_log WHERE action = ?")
                .bind(action)
                .fetch_one(&self.pool)
                .await
                .unwrap();
        n
    }
}

async fn seed_legacy(main: &MySqlPool, main_db: &str, db: &str) {
    for t in LEGACY_TABLES {
        let sql = format!("CREATE TABLE `{db}`.`{t}` LIKE `{main_db}`.`{t}`");
        sqlx::query(&sql).execute(main).await.unwrap();
    }
    for (t, id_col) in [("weblm_players", "player_id"), ("weblm_admin", "player_id")] {
        let sql = format!(
            "INSERT INTO `{db}`.`{t}` SELECT * FROM `{main_db}`.`{t}` WHERE {id_col} = 1 LIMIT 1"
        );
        sqlx::query(&sql).execute(main).await.unwrap();
    }
    // Pin the stock state regardless of what other suites did to the shared copy.
    let pwd = evo_next::auth::service::hash_password("changeme").unwrap();
    sqlx::query(&format!(
        "UPDATE `{db}`.weblm_players SET name = 'Admin', pwd = ?, approved = 'yes', \
         rejected = 0, rejectReason = '' WHERE player_id = 1"
    ))
    .bind(pwd)
    .execute(main)
    .await
    .unwrap();
    sqlx::query(&format!(
        "UPDATE `{db}`.weblm_admin SET admin_full = 'yes' WHERE player_id = 1"
    ))
    .execute(main)
    .await
    .unwrap();
}
