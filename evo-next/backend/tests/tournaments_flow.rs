//! Group results, standings, knockout generation and advancement through to a champion.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::tourney::{ctx, id_of, knockout_match, matches_of, Ctx};
use serde_json::Value;

fn group_match_between(d: &Value, a: i64, b: i64) -> Value {
    matches_of(d, "group")
        .into_iter()
        .find(|m| {
            let (h, w) = (
                m["homeEntryId"].as_i64().unwrap(),
                m["awayEntryId"].as_i64().unwrap(),
            );
            (h == a && w == b) || (h == b && w == a)
        })
        .unwrap()
}

fn entry_ids(d: &Value) -> Vec<i64> {
    d["entries"].as_array().unwrap().iter().map(id_of).collect()
}

fn row<'a>(d: &'a Value, group: &str, entry: i64) -> &'a Value {
    d["standings"][group]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["entryId"] == entry)
        .unwrap()
}

#[tokio::test]
async fn manual_group_result_updates_standings() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 1, 2, 1).await;
    let d = c.detail(tid).await;
    let e = entry_ids(&d);
    let m = group_match_between(&d, e[0], e[1]);
    let (home, away) = (
        m["homeEntryId"].as_i64().unwrap(),
        m["awayEntryId"].as_i64().unwrap(),
    );

    let r = c.score(tid, id_of(&m), 3, 1, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    let played = d["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| id_of(x) == id_of(&m))
        .unwrap();
    assert_eq!(played["status"], "played");
    assert_eq!(played["source"], "manual");
    assert!(played["playedAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!(played["homeScore"], 3);
    assert!(played["winnerEntryId"].is_null());

    let (w, l) = (row(d, "A", home), row(d, "A", away));
    assert_eq!(
        (
            w["points"].as_i64(),
            w["position"].as_i64(),
            w["gd"].as_i64()
        ),
        (Some(3), Some(1), Some(2))
    );
    assert_eq!(
        (l["points"].as_i64(), l["lost"].as_i64(), l["ga"].as_i64()),
        (Some(0), Some(1), Some(3))
    );
    // Entries without games are still listed, ranked after the winner.
    assert_eq!(d["standings"]["A"].as_array().unwrap().len(), 4);

    // A correction flips the table; draws are allowed in the group stage and penalties are ignored.
    let r = c.score(tid, id_of(&m), 2, 2, Some("home")).await;
    assert_eq!(r.status, StatusCode::OK);
    let d = &r.body["data"];
    assert_eq!(row(d, "A", home)["points"], 1);
    assert_eq!(row(d, "A", away)["drawn"], 1);
    assert!(d["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| id_of(x) == id_of(&m))
        .unwrap()["winnerEntryId"]
        .is_null());
}

#[tokio::test]
async fn score_validation_and_unknown_ids() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 1, 2, 1).await;
    let d = c.detail(tid).await;
    let mid = id_of(&matches_of(&d, "group")[0]);
    for (h, a, p) in [(-1, 0, None), (0, 100, None), (1, 0, Some("both"))] {
        assert_eq!(
            c.score(tid, mid, h, a, p).await.status,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        c.score(tid, 999_999_999, 1, 0, None).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        c.score(999_999_999, mid, 1, 0, None).await.status,
        StatusCode::NOT_FOUND
    );
    // A match of another tournament is not addressable through this one.
    let (other, _) = c.drawn(4, 1, 2, 1).await;
    let foreign = id_of(&matches_of(&c.detail(other).await, "group")[0]);
    assert_eq!(
        c.score(tid, foreign, 1, 0, None).await.status,
        StatusCode::NOT_FOUND
    );
    let bad = c
        .admin_req(
            "PUT",
            "/api/admin/tournaments/abc/matches/1",
            Some(serde_json::json!({"homeScore": 1, "awayScore": 0})),
        )
        .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn knockout_is_blocked_until_every_group_match_is_played() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 1, 2, 1).await;
    let r = c.knockout(tid).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(r.body["detail"].as_str().unwrap().contains("pending"));

    let d = c.detail(tid).await;
    let all = matches_of(&d, "group");
    for m in &all[..all.len() - 1] {
        c.score(tid, id_of(m), 1, 0, None).await;
    }
    assert_eq!(c.knockout(tid).await.status, StatusCode::CONFLICT);
    c.score(tid, id_of(all.last().unwrap()), 0, 0, None).await;
    assert_eq!(c.knockout(tid).await.status, StatusCode::OK);
    // Not twice.
    assert_eq!(c.knockout(tid).await.status, StatusCode::CONFLICT);
}

async fn full_bracket(c: &Ctx) -> (i64, Value) {
    let (tid, _) = c.drawn(8, 2, 2, 1).await;
    c.play_all_groups(tid).await;
    let r = c.knockout(tid).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    (tid, r.body["data"].clone())
}

#[tokio::test]
async fn knockout_generation_cross_seeds_two_groups() {
    let Some(c) = ctx().await else { return };
    let (_, d) = full_bracket(&c).await;
    assert_eq!(d["tournament"]["status"], "knockout");
    let ko = matches_of(&d, "knockout");
    assert_eq!(ko.len(), 3);
    assert_eq!(ko.iter().filter(|m| m["round"] == 1).count(), 2);
    assert!(ko
        .iter()
        .all(|m| m["groupLabel"].is_null() && m["status"] == "pending"));
    let semi1 = knockout_match(&d, 1, 1);
    let semi2 = knockout_match(&d, 1, 2);
    let fin = knockout_match(&d, 2, 1);
    assert!(fin["homeEntryId"].is_null() && fin["awayEntryId"].is_null());
    // Qualifiers: A1 vs B2 and B1 vs A2 (the two semis never pair same-group players).
    let group_of = |entry: &Value| {
        let id = entry.as_i64().unwrap();
        d["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| id_of(e) == id)
            .unwrap()["groupLabel"]
            .as_str()
            .unwrap()
            .to_string()
    };
    for s in [&semi1, &semi2] {
        assert_ne!(group_of(&s["homeEntryId"]), group_of(&s["awayEntryId"]));
    }
}

#[tokio::test]
async fn advances_to_champion_with_penalties_and_locking() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = full_bracket(&c).await;
    let (s1, s2, fin) = (
        knockout_match(&d, 1, 1),
        knockout_match(&d, 1, 2),
        knockout_match(&d, 2, 1),
    );

    // Final has no participants yet; a tie needs a penalties winner.
    assert_eq!(
        c.score(tid, id_of(&fin), 1, 0, None).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        c.score(tid, id_of(&s1), 1, 1, None).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let r = c.score(tid, id_of(&s1), 1, 1, Some("away")).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let away1 = s1["awayEntryId"].as_i64().unwrap();
    let f = knockout_match(&r.body["data"], 2, 1);
    assert_eq!(f["homeEntryId"], away1);
    assert_eq!(
        knockout_match(&r.body["data"], 1, 1)["winnerEntryId"],
        away1
    );

    let r = c.score(tid, id_of(&s2), 3, 0, None).await;
    let home2 = s2["homeEntryId"].as_i64().unwrap();
    assert_eq!(knockout_match(&r.body["data"], 2, 1)["awayEntryId"], home2);
    assert_eq!(r.body["data"]["tournament"]["status"], "knockout");
    assert!(r.body["data"]["champion"].is_null());

    let r = c.score(tid, id_of(&fin), 2, 0, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["data"]["tournament"]["status"], "finished");
    assert_eq!(r.body["data"]["champion"], away1);

    // Semifinal 1 winner cannot change once the final is decided; same winner is a harmless edit.
    let locked = c.score(tid, id_of(&s1), 1, 0, None).await;
    assert_eq!(locked.status, StatusCode::CONFLICT);
    assert_eq!(
        c.score(tid, id_of(&s1), 4, 4, Some("away")).await.status,
        StatusCode::OK
    );
    // The final stays correctable after the tournament finished.
    let r = c.score(tid, id_of(&fin), 0, 2, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["data"]["champion"], home2);
    assert_eq!(r.body["data"]["tournament"]["status"], "finished");
    // Group results are frozen once the knockout exists.
    let group = matches_of(&r.body["data"], "group");
    assert_eq!(
        c.score(tid, id_of(&group[0]), 5, 5, None).await.status,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn changing_a_winner_before_the_next_round_is_decided_replaces_the_slot() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = full_bracket(&c).await;
    let s1 = knockout_match(&d, 1, 1);
    c.score(tid, id_of(&s1), 2, 0, None).await;
    let r = c.score(tid, id_of(&s1), 0, 2, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        knockout_match(&r.body["data"], 2, 1)["homeEntryId"],
        s1["awayEntryId"]
    );
}
