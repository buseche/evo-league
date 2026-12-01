//! Tournament test fixtures: an admin and a plain user session plus helpers that drive the
//! real HTTP API, so tests exercise routing, auth, validation and SQL together.
#![allow(dead_code)]

use axum::http::StatusCode;
use axum::Router;
use serde_json::{json, Value};
use sqlx::MySqlPool;

use super::{build_state_with, register_player, send, unique_name, Reply};
use evo_next::routes::build_router;

pub struct Ctx {
    pub pool: MySqlPool,
    pub app: Router,
    pub admin: String,
    pub user: String,
    pub user_id: i32,
}

pub async fn ctx() -> Option<Ctx> {
    ctx_with(&[]).await
}

pub async fn ctx_with(extra: &[(&str, String)]) -> Option<Ctx> {
    let (pool, state) = build_state_with(true, false, extra).await?;
    let app = build_router(state);
    let (admin_id, admin) = register_player(&app, &pool, &unique_name()).await;
    sqlx::query("INSERT INTO weblm_admin (player_id, admin_full) VALUES (?, 'yes')")
        .bind(admin_id)
        .execute(&pool)
        .await
        .unwrap();
    let (user_id, user) = register_player(&app, &pool, &unique_name()).await;
    Some(Ctx {
        pool,
        app,
        admin,
        user,
        user_id,
    })
}

impl Ctx {
    pub async fn admin_req(&self, method: &str, uri: &str, body: Option<Value>) -> Reply {
        send(&self.app, method, uri, body, Some(&self.admin)).await
    }

    pub async fn user_req(&self, method: &str, uri: &str, body: Option<Value>) -> Reply {
        send(&self.app, method, uri, body, Some(&self.user)).await
    }

    pub async fn new_players(&self, n: usize) -> Vec<i32> {
        let tag = unique_name();
        let mut ids = Vec::new();
        for i in 0..n {
            let name = format!("{}{i}", &tag[..tag.len().min(14)]);
            ids.push(super::seed::approved_player(&self.pool, &name).await);
        }
        ids
    }

    pub async fn create(&self, groups: i64, quals: i64, legs: i64, starts: Option<&str>) -> i64 {
        let mut body = json!({"name": "Cup", "numGroups": groups, "qualifiersPerGroup": quals, "groupLegs": legs});
        if let Some(s) = starts {
            body["startsAt"] = json!(s);
        }
        let r = self
            .admin_req("POST", "/api/admin/tournaments", Some(body))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        r.body["data"]["id"].as_i64().unwrap()
    }

    pub async fn set_entries(&self, tid: i64, ids: &[i32]) -> Reply {
        let uri = format!("/api/admin/tournaments/{tid}/entries");
        self.admin_req("PUT", &uri, Some(json!({"playerIds": ids})))
            .await
    }

    pub async fn draw(&self, tid: i64, mode: &str) -> Reply {
        let uri = format!("/api/admin/tournaments/{tid}/draw");
        self.admin_req("POST", &uri, Some(json!({"mode": mode})))
            .await
    }

    pub async fn score(&self, tid: i64, mid: i64, h: i64, a: i64, pen: Option<&str>) -> Reply {
        let mut body = json!({"homeScore": h, "awayScore": a});
        if let Some(p) = pen {
            body["penaltiesWinner"] = json!(p);
        }
        let uri = format!("/api/admin/tournaments/{tid}/matches/{mid}");
        self.admin_req("PUT", &uri, Some(body)).await
    }

    pub async fn knockout(&self, tid: i64) -> Reply {
        let uri = format!("/api/admin/tournaments/{tid}/knockout");
        self.admin_req("POST", &uri, None).await
    }

    pub async fn detail(&self, tid: i64) -> Value {
        let r = self
            .user_req("GET", &format!("/api/tournaments/{tid}"), None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["data"].clone()
    }

    /// Creates a tournament, sets `n` fresh players as entries and draws it (seeded).
    pub async fn drawn(&self, n: usize, groups: i64, quals: i64, legs: i64) -> (i64, Vec<i32>) {
        let tid = self.create(groups, quals, legs, None).await;
        let ids = self.new_players(n).await;
        let r = self.set_entries(tid, &ids).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let r = self.draw(tid, "seeded").await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        (tid, ids)
    }

    /// Plays every pending group match as a 1-0 home win.
    pub async fn play_all_groups(&self, tid: i64) {
        let d = self.detail(tid).await;
        for m in matches_of(&d, "group") {
            if m["status"] == "pending" {
                let r = self.score(tid, m["id"].as_i64().unwrap(), 1, 0, None).await;
                assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
            }
        }
    }
}

pub fn matches_of(detail: &Value, stage: &str) -> Vec<Value> {
    detail["matches"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["stage"] == stage)
        .cloned()
        .collect()
}

pub fn knockout_match(detail: &Value, round: i64, slot: i64) -> Value {
    matches_of(detail, "knockout")
        .into_iter()
        .find(|m| m["round"] == round && m["slot"] == slot)
        .unwrap_or_else(|| panic!("no knockout match {round}/{slot}"))
}

pub fn id_of(v: &Value) -> i64 {
    v["id"].as_i64().unwrap()
}
