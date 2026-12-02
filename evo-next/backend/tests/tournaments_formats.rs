//! Final-phase formats: league only, league then final league, groups then final league, and
//! format validation. Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::formats::{count_stage, status_of};
use common::tourney::{ctx, matches_of};
use serde_json::json;

#[tokio::test]
async fn legacy_body_defaults_to_a_single_leg_knockout() {
    let Some(c) = ctx().await else { return };
    let r = c.create_fmt(2, 2, json!({})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let t = &r.body["data"];
    assert_eq!(t["finalFormat"], "knockout");
    assert_eq!(
        (
            t["knockoutLegs"].clone(),
            t["finalLegs"].clone(),
            t["finalLeagueLegs"].clone(),
            t["thirdPlace"].clone()
        ),
        (1.into(), 1.into(), 1.into(), false.into())
    );
}

#[tokio::test]
async fn invalid_formats_are_rejected() {
    let Some(c) = ctx().await else { return };
    let cases = [
        (2, 2, json!({"finalFormat": "none"})),
        (1, 3, json!({"thirdPlace": true})),
        (2, 2, json!({"knockoutLegs": 3})),
        (2, 2, json!({"finalLegs": 0})),
        (2, 2, json!({"finalFormat": "league", "finalLeagueLegs": 3})),
        (2, 2, json!({"finalFormat": "bogus"})),
        (1, 1, json!({"finalFormat": "league"})),
    ];
    for (g, q, extra) in cases {
        let r = c.create_fmt(g, q, extra.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{extra}");
    }
}

#[tokio::test]
async fn league_only_finishes_with_the_last_match_and_allows_corrections() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(4, 1, 1, json!({"finalFormat": "none"}))
        .await;
    let d = c.detail(tid).await;
    assert_eq!(status_of(&d), "finished");
    let leader = d["standings"]["A"][0]["entryId"].clone();
    assert_eq!(d["champion"], leader);
    assert_eq!(d["podium"]["first"], leader);
    assert_eq!(d["podium"]["second"], d["standings"]["A"][1]["entryId"]);
    assert_eq!(d["podium"]["third"], d["standings"]["A"][2]["entryId"]);

    let m = &matches_of(&d, "group")[0];
    let r = c.score(tid, m["id"].as_i64().unwrap(), 0, 5, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(status_of(&r.body["data"]), "finished");
    assert_eq!(c.advance(tid).await.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn league_then_final_league_crowns_the_final_table_leader() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(
            6,
            1,
            3,
            json!({"finalFormat": "league", "finalLeagueLegs": 1}),
        )
        .await;
    assert_eq!(status_of(&c.detail(tid).await), "groups");
    let r = c.advance(tid).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(status_of(d), "final_league");
    assert_eq!(count_stage(d, "final_league"), 3);
    assert_eq!(d["finalStandings"].as_array().unwrap().len(), 3);
    assert!(d["champion"].is_null());

    let g = matches_of(d, "group")[0]["id"].as_i64().unwrap();
    assert_eq!(
        c.score(tid, g, 2, 2, None).await.status,
        StatusCode::CONFLICT
    );

    for m in matches_of(d, "final_league") {
        let r = c.score(tid, m["id"].as_i64().unwrap(), 1, 0, None).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    let d = c.detail(tid).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["champion"], d["finalStandings"][0]["entryId"]);
    assert_eq!(d["podium"]["third"], d["finalStandings"][2]["entryId"]);
}

#[tokio::test]
async fn groups_then_double_round_final_league() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(
            8,
            2,
            2,
            json!({"finalFormat": "league", "finalLeagueLegs": 2}),
        )
        .await;
    let r = c.advance(tid).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(count_stage(&r.body["data"], "final_league"), 12);
}

#[tokio::test]
async fn advance_is_refused_while_group_matches_are_pending() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 1, 2, 1).await;
    assert_eq!(c.advance(tid).await.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn third_place_with_fewer_than_four_real_qualifiers_is_rejected_before_writing() {
    let Some(c) = ctx().await else { return };
    // One group of three entries passes the draw (2 needed) but only 3 qualify, so the
    // bracket would hold a bye in a semi-final and the third-place pair could never form.
    let tid = c
        .ready_to_advance(3, 1, 4, json!({"thirdPlace": true}))
        .await;
    let r = c.advance(tid).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{:?}", r.body);
    assert!(r.body["detail"].as_str().unwrap().contains("third"));
    let d = c.detail(tid).await;
    assert_eq!(status_of(&d), "groups");
    assert_eq!(count_stage(&d, "knockout"), 0);
    assert_eq!(count_stage(&d, "third_place"), 0);
}
