//! Helpers for tournaments with a configurable final phase and two-legged ties.
#![allow(dead_code)]

use axum::http::StatusCode;
use serde_json::{json, Value};

use super::tourney::{id_of, Ctx};

impl Ctx {
    /// Creates a tournament with the legacy fields plus `extra` format fields.
    pub async fn create_fmt(&self, groups: i64, quals: i64, extra: Value) -> super::Reply {
        let mut body = json!({"name": "Cup", "numGroups": groups, "qualifiersPerGroup": quals, "groupLegs": 1});
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        self.admin_req("POST", "/api/admin/tournaments", Some(body))
            .await
    }

    /// Creates, enters `n` players, draws (seeded) and plays every group match 1-0.
    pub async fn ready_to_advance(&self, n: usize, groups: i64, quals: i64, extra: Value) -> i64 {
        let r = self.create_fmt(groups, quals, extra).await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let tid = r.body["data"]["id"].as_i64().unwrap();
        let ids = self.new_players(n).await;
        assert_eq!(self.set_entries(tid, &ids).await.status, StatusCode::OK);
        assert_eq!(self.draw(tid, "seeded").await.status, StatusCode::OK);
        self.play_all_groups(tid).await;
        tid
    }

    pub async fn advance(&self, tid: i64) -> super::Reply {
        let uri = format!("/api/admin/tournaments/{tid}/advance");
        self.admin_req("POST", &uri, None).await
    }

    pub async fn score_ok(&self, tid: i64, mid: i64, h: i64, a: i64, pen: Option<&str>) -> Value {
        let r = self.score(tid, mid, h, a, pen).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["data"].clone()
    }
}

pub fn leg_match(d: &Value, stage: &str, round: i64, slot: i64, leg: i64) -> Value {
    d["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| {
            m["stage"] == stage && m["round"] == round && m["slot"] == slot && m["leg"] == leg
        })
        .cloned()
        .unwrap_or_else(|| panic!("no {stage} match {round}/{slot} leg {leg}"))
}

pub fn count_stage(d: &Value, stage: &str) -> usize {
    d["matches"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["stage"] == stage)
        .count()
}

pub fn status_of(d: &Value) -> String {
    d["tournament"]["status"].as_str().unwrap().to_string()
}

pub fn mid(m: &Value) -> i64 {
    id_of(m)
}
