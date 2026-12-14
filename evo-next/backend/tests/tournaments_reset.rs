//! Admin delete (any status) and reset to draft. Both must leave the shared Sixserver tables
//! alone. The linker scans every tournament, so the one test that runs it takes LOCK.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::formats::{count_stage, mid, status_of};
use common::sixgame::{duel, game, now, six_link};
use common::tourney::{ctx, id_of, matches_of, Ctx};
use evo_next::tournaments::linker::link_once;
use serde_json::{json, Value};
use tokio::sync::Mutex;

static LOCK: Mutex<()> = Mutex::const_new(());

/// Plays a pure knockout of 4 players to the end: 1-0 on every ready match.
async fn finished_knockout(c: &Ctx) -> i64 {
    let r = c
        .admin_req(
            "POST",
            "/api/admin/tournaments",
            Some(json!({"name": "KO", "groupStage": false})),
        )
        .await;
    let tid = r.body["data"]["id"].as_i64().unwrap();
    let ids = c.new_players(4).await;
    assert_eq!(c.set_entries(tid, &ids).await.status, StatusCode::OK);
    assert_eq!(c.draw(tid, "seeded").await.status, StatusCode::OK);
    assert_eq!(status_of(&c.detail(tid).await), "knockout");
    loop {
        let d = c.detail(tid).await;
        let next = d["matches"].as_array().unwrap().iter().find(|m| {
            m["status"] == "pending" && !m["homeEntryId"].is_null() && !m["awayEntryId"].is_null()
        });
        let Some(m) = next else { break };
        c.score_ok(tid, mid(m), 1, 0, None).await;
    }
    assert_eq!(status_of(&c.detail(tid).await), "finished");
    tid
}

async fn final_league(c: &Ctx) -> i64 {
    let tid = c
        .ready_to_advance(
            6,
            1,
            3,
            json!({"finalFormat": "league", "finalLeagueLegs": 1}),
        )
        .await;
    assert_eq!(c.advance(tid).await.status, StatusCode::OK);
    tid
}

async fn knockout_after_groups(c: &Ctx) -> i64 {
    let tid = c.ready_to_advance(8, 2, 2, json!({})).await;
    assert_eq!(c.advance(tid).await.status, StatusCode::OK);
    tid
}

/// One tournament per status, with its label.
async fn one_per_status(c: &Ctx) -> Vec<(&'static str, i64)> {
    let (groups, _) = c.drawn(4, 2, 1, 1).await;
    vec![
        ("groups", groups),
        ("final_league", final_league(c).await),
        ("knockout", knockout_after_groups(c).await),
        ("finished", finished_knockout(c).await),
    ]
}

async fn count(c: &Ctx, table: &str, tid: i64) -> i64 {
    let (n,): (i64,) = sqlx::query_as(&format!(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM {table} WHERE tournament_id = ?"
    ))
    .bind(tid)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    n
}

async fn six_totals(c: &Ctx) -> (i64, i64) {
    let q = |t: &str| format!("SELECT CAST(COUNT(*) AS SIGNED) FROM {t}");
    let (a,): (i64,) = sqlx::query_as(&q("six_matches"))
        .fetch_one(&c.pool)
        .await
        .unwrap();
    let (b,): (i64,) = sqlx::query_as(&q("six_matches_played"))
        .fetch_one(&c.pool)
        .await
        .unwrap();
    (a, b)
}

async fn audit_count(c: &Ctx, action: &str, details_like: &str) -> i64 {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM evo_audit_log WHERE action = ? AND details LIKE ?",
    )
    .bind(action)
    .bind(details_like)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    n
}

fn reset_uri(tid: i64) -> String {
    format!("/api/admin/tournaments/{tid}/reset")
}

fn delete_uri(tid: i64) -> String {
    format!("/api/admin/tournaments/{tid}")
}

#[tokio::test]
async fn delete_works_in_every_status_and_removes_all_dependents() {
    let Some(c) = ctx().await else { return };
    for (status, tid) in one_per_status(&c).await {
        assert_eq!(status_of(&c.detail(tid).await), status);
        assert!(
            count(&c, "evo_tournament_matches", tid).await > 0,
            "{status}"
        );
        let r = c.admin_req("DELETE", &delete_uri(tid), None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{status}: {:?}", r.body);
        for table in [
            "evo_tournaments",
            "evo_tournament_entries",
            "evo_tournament_matches",
        ] {
            let col = if table == "evo_tournaments" {
                "id"
            } else {
                "tournament_id"
            };
            let (n,): (i64,) =
                sqlx::query_as(&format!("SELECT COUNT(*) FROM {table} WHERE {col} = ?"))
                    .bind(tid)
                    .fetch_one(&c.pool)
                    .await
                    .unwrap();
            assert_eq!(n, 0, "{status}: {table}");
        }
        assert_eq!(
            c.user_req("GET", &format!("/api/tournaments/{tid}"), None)
                .await
                .status,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            audit_count(&c, "tournament.delete", &format!("%#{tid} %")).await,
            1
        );
    }
}

#[tokio::test]
async fn reset_returns_every_non_draft_status_to_draft_keeping_entries() {
    let Some(c) = ctx().await else { return };
    for (status, tid) in one_per_status(&c).await {
        let before = c.detail(tid).await;
        let mut players: Vec<i64> = before["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["playerId"].as_i64().unwrap())
            .collect();
        players.sort();
        let config = before["tournament"].clone();

        let r = c.admin_req("POST", &reset_uri(tid), None).await;
        assert_eq!(r.status, StatusCode::OK, "{status}: {:?}", r.body);
        let d = &r.body["data"];
        assert_eq!(status_of(d), "draft", "{status}");
        assert_eq!(d["matches"], json!([]), "{status}");
        assert!(d["champion"].is_null(), "{status}");
        assert_eq!(
            count(&c, "evo_tournament_matches", tid).await,
            0,
            "{status}"
        );

        let mut kept: Vec<i64> = d["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["playerId"].as_i64().unwrap())
            .collect();
        kept.sort();
        assert_eq!(kept, players, "{status}: entries preserved");
        assert!(d["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["groupLabel"].is_null()));
        for key in [
            "name",
            "numGroups",
            "qualifiersPerGroup",
            "finalFormat",
            "groupStage",
        ] {
            assert_eq!(d["tournament"][key], config[key], "{status}: {key}");
        }
        assert_eq!(
            audit_count(&c, "tournament.reset", &format!("%#{tid} %")).await,
            1
        );
    }
}

#[tokio::test]
async fn a_reset_tournament_can_be_edited_and_drawn_again() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 2, 1, 1).await;
    assert_eq!(c.admin_req("POST", &reset_uri(tid), None).await.status, 200);
    let extra = c.new_players(2).await;
    let mut ids: Vec<i32> = Vec::new();
    for e in c.detail(tid).await["entries"].as_array().unwrap() {
        ids.push(e["playerId"].as_i64().unwrap() as i32);
    }
    ids.extend(extra);
    assert_eq!(c.set_entries(tid, &ids).await.status, StatusCode::OK);
    let r = c.draw(tid, "random").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(status_of(&r.body["data"]), "groups");
    assert_eq!(r.body["data"]["entries"].as_array().unwrap().len(), 6);
}

#[tokio::test]
async fn reset_of_a_draft_is_a_conflict_and_unknown_ids_are_404() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let r = c.admin_req("POST", &reset_uri(tid), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["status"], 409);
    assert_eq!(status_of(&c.detail(tid).await), "draft");
    let r = c.admin_req("POST", &reset_uri(999_999_999), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = c.admin_req("DELETE", &delete_uri(999_999_999), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn non_admins_cannot_delete_or_reset_a_drawn_tournament() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 2, 1, 1).await;
    let r = c.user_req("POST", &reset_uri(tid), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = c.user_req("DELETE", &delete_uri(tid), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let d = c.detail(tid).await;
    assert_eq!(status_of(&d), "groups");
    assert!(count_stage(&d, "group") > 0);
}

#[tokio::test]
async fn reset_and_delete_leave_sixserver_tables_untouched() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 1, None).await;
    let det = c.detail(d.tid).await;
    let fx: Value = matches_of(&det, "group")[0].clone();
    let home = det["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == fx["homeEntryId"])
        .unwrap()["playerId"]
        .clone();
    let h = d.players.iter().position(|p| home == *p).unwrap();
    let six = game(&c, &d, h, 1 - h, (2, 1), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    assert_eq!(six_link(&c, id_of(&fx)).await, Some(six));
    let totals = six_totals(&c).await;

    assert_eq!(
        c.admin_req("POST", &reset_uri(d.tid), None).await.status,
        200
    );
    assert_eq!(six_totals(&c).await, totals);
    assert_eq!(count(&c, "evo_tournament_matches", d.tid).await, 0);
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM six_matches WHERE id = ?")
        .bind(six)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);

    assert_eq!(
        c.admin_req("DELETE", &delete_uri(d.tid), None).await.status,
        204
    );
    assert_eq!(six_totals(&c).await, totals);
}
