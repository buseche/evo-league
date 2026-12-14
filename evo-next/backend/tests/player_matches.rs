//! /api/me/matches content: sides, teams, participants, isolation, validation.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use axum::Router;
use common::seed::{self, MatchSeed};
use common::{build_state, register_player, send, unique_name};
use evo_next::routes::build_router;
use serde_json::Value;
use sqlx::MySqlPool;

async fn setup() -> Option<(MySqlPool, Router)> {
    let (pool, state) = build_state(true, false).await?;
    Some((pool, build_router(state)))
}

fn items(body: &Value) -> &Vec<Value> {
    body["data"]["items"].as_array().unwrap()
}

#[tokio::test]
async fn home_away_draw_and_team_mapping() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let n = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &n).await;
    let (xuid, _) = register_player(&app, &pool, &unique_name()).await;
    let me = seed::profile(&pool, uid, &format!("{n}me"), 0, 0).await;
    let me2 = seed::profile(&pool, uid, &format!("{n}m2"), 1, 0).await;
    let foe = seed::profile(&pool, xuid, &format!("{n}foe"), 0, 0).await;
    let mate = seed::profile(&pool, xuid, &format!("{n}mate"), 1, 0).await;
    let foe2 = seed::profile(&pool, xuid, &format!("{n}foe2"), 2, 0).await;

    let ha = format!("{:0>32}", format!("a{n}"));
    let hb = format!("{:0>32}", format!("b{n}"));
    let pa = seed::patch(&pool, &ha).await;
    let pb = seed::patch(&pool, &hb).await;
    seed::map_team(&pool, pa, 11, 106).await; // Chelsea
    seed::map_team(&pool, pb, 12, 100).await; // Arsenal

    // m1: home win 3-1 with mapped teams on both sides (different patches).
    let m1 = seed::insert_match(
        &pool,
        &MatchSeed {
            score: (3, 1),
            played_at: 1_700_000_000,
            hashes: (&ha, &hb),
            teams: (11, 12),
            ..Default::default()
        },
    )
    .await;
    seed::played(&pool, m1, me, true, (12, 7)).await;
    seed::played(&pool, m1, foe, false, (-12, -7)).await;
    // m2: away loss 2v2 with unmapped teams; me2 is the user's profile here.
    let m2 = seed::insert_match(
        &pool,
        &MatchSeed {
            score: (4, 2),
            played_at: 1_700_003_600,
            teams: (99, 98),
            ..Default::default()
        },
    )
    .await;
    seed::played(&pool, m2, foe, true, (5, 3)).await;
    seed::played(&pool, m2, mate, true, (5, 3)).await;
    seed::played(&pool, m2, me2, false, (-5, -3)).await;
    seed::played(&pool, m2, foe2, false, (-5, -3)).await;
    // m3: draw as away, only the home team is mapped (partial).
    let m3 = seed::insert_match(
        &pool,
        &MatchSeed {
            score: (2, 2),
            played_at: 1_700_007_200,
            hashes: (&ha, &hb),
            teams: (11, 77),
            ..Default::default()
        },
    )
    .await;
    seed::played(&pool, m3, foe, true, (0, 0)).await;
    seed::played(&pool, m3, me, false, (0, 0)).await;
    // Someone else's match must never appear.
    let other = seed::insert_match(&pool, &MatchSeed::default()).await;
    seed::played(&pool, other, foe, true, (0, 0)).await;
    seed::played(&pool, other, mate, false, (0, 0)).await;

    let r = send(&app, "GET", "/api/me/matches", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    let list = items(&r.body);
    let ids: Vec<i64> = list.iter().map(|i| i["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![m3, m2, m1], "newest first, no foreign matches");
    assert!(r.body["data"]["nextCursor"].is_null());

    let (d, l, w) = (&list[0], &list[1], &list[2]);
    assert_eq!(w["result"], "W");
    assert_eq!(w["isHome"], true);
    assert_eq!(
        (w["homeScore"].as_i64(), w["awayScore"].as_i64()),
        (Some(3), Some(1))
    );
    assert_eq!(w["playedAt"], "2023-11-14T22:13:20Z");
    assert_eq!(w["lobbyName"], "Lobby A");
    assert_eq!(w["minutes"], 10);
    assert_eq!(w["myProfileId"], me);
    assert_eq!(w["myProfileName"], format!("{n}me"));
    assert_eq!(
        (w["pointsDiff"].as_i64(), w["ratingDiff"].as_i64()),
        (Some(12), Some(7))
    );
    assert_eq!(w["homeTeam"], "Chelsea");
    assert_eq!(w["awayTeam"], "Arsenal");
    assert_eq!(w["homePlayers"], serde_json::json!([format!("{n}me")]));
    assert_eq!(w["awayPlayers"], serde_json::json!([format!("{n}foe")]));

    assert_eq!(l["result"], "L");
    assert_eq!(l["isHome"], false);
    assert_eq!(l["myProfileName"], format!("{n}m2"));
    assert_eq!(l["pointsDiff"], -5);
    assert!(l["homeTeam"].is_null() && l["awayTeam"].is_null());
    assert_eq!(l["homePlayers"].as_array().unwrap().len(), 2);
    assert_eq!(l["awayPlayers"].as_array().unwrap().len(), 2);

    assert_eq!(d["result"], "D");
    assert_eq!(d["homeTeam"], "Chelsea");
    assert!(d["awayTeam"].is_null());
}

#[tokio::test]
async fn invalid_params_are_422_problem_json() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = register_player(&app, &pool, &unique_name()).await;
    for q in [
        "cursor=abc",
        "cursor=0",
        "cursor=-1",
        "limit=0",
        "limit=51",
        "limit=x",
    ] {
        let r = send(
            &app,
            "GET",
            &format!("/api/me/matches?{q}"),
            None,
            Some(&cookie),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{q}");
        assert_eq!(r.body["status"], 422);
        assert!(r.body["detail"].is_string());
    }
}

#[tokio::test]
async fn player_without_matches_gets_empty_page() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = register_player(&app, &pool, &unique_name()).await;
    let r = send(&app, "GET", "/api/me/matches", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(items(&r.body).is_empty());
    assert!(r.body["data"]["nextCursor"].is_null());
}

async fn insert_info(pool: &MySqlPool, match_id: i64, kind: &str, duration: i32, time: i32) {
    sqlx::query(
        "INSERT INTO six_matches_info (matchId, type, matchStart, duration, matchTime, timeLimit, \
         numberOfPauses, conditionSetting, injuries, maxNoOfSubstitutions, matchTypeEx, \
         matchTypePk, timeSetting, season, weather) \
         VALUES (?, ?, FROM_UNIXTIME(1700000000), ?, ?, 2, 3, 4, 0, 6, 1, 0, 1, 2, 3)",
    )
    .bind(match_id)
    .bind(kind)
    .bind(duration)
    .bind(time)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn settings_come_from_final_info_row_or_are_null() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let n = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &n).await;
    let (xuid, _) = register_player(&app, &pool, &unique_name()).await;
    let me = seed::profile(&pool, uid, &format!("{n}me"), 0, 0).await;
    let foe = seed::profile(&pool, xuid, &format!("{n}foe"), 0, 0).await;

    let with_info = seed::insert_match(&pool, &MatchSeed::default()).await;
    let in_progress_only = seed::insert_match(&pool, &MatchSeed::default()).await;
    let without = seed::insert_match(&pool, &MatchSeed::default()).await;
    for m in [with_info, in_progress_only, without] {
        seed::played(&pool, m, me, true, (0, 0)).await;
        seed::played(&pool, m, foe, false, (0, 0)).await;
    }
    // The in-progress snapshot must never win over the final one.
    insert_info(&pool, with_info, "U", 111, 5).await;
    insert_info(&pool, with_info, "F", 612, 1).await;
    insert_info(&pool, in_progress_only, "U", 50, 0).await;

    let r = send(&app, "GET", "/api/me/matches", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    let list = items(&r.body);
    assert_eq!(list.len(), 3);
    let by_id = |id: i64| list.iter().find(|i| i["id"] == id).unwrap();

    let s = &by_id(with_info)["settings"];
    assert_eq!(s["durationSeconds"], 612);
    assert_eq!(s["matchTime"], 1);
    assert_eq!(s["timeLimit"], 2);
    assert_eq!(s["pauses"], 3);
    assert_eq!(s["condition"], 4);
    assert_eq!(s["injuries"], 0);
    assert_eq!(s["maxSubstitutions"], 6);
    assert_eq!(s["extraTime"], 1);
    assert_eq!(s["penalties"], 0);
    assert_eq!(s["timeOfDay"], 1);
    assert_eq!(s["season"], 2);
    assert_eq!(s["weather"], 3);
    assert!(by_id(in_progress_only)["settings"].is_null());
    assert!(by_id(without)["settings"].is_null());
}
