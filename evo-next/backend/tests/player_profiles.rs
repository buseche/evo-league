//! /api/me/profiles, /api/me/summary and auth gating. Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use axum::Router;
use common::seed;
use common::{build_state, register_player, send, unique_name};
use evo_next::routes::build_router;
use sqlx::MySqlPool;

async fn setup() -> Option<(MySqlPool, Router)> {
    let (pool, state) = build_state(true, false).await?;
    Some((pool, build_router(state)))
}

fn json_i(v: &serde_json::Value) -> i64 {
    v.as_i64().unwrap()
}

#[tokio::test]
async fn all_routes_require_a_session() {
    let Some((_, app)) = setup().await else {
        return;
    };
    for uri in ["/api/me/profiles", "/api/me/matches", "/api/me/summary"] {
        let r = send(&app, "GET", uri, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(r.body["status"], 401);
    }
}

#[tokio::test]
async fn profiles_list_own_live_profiles_in_ordinal_order() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let name = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &name).await;
    let (other_uid, _) = register_player(&app, &pool, &unique_name()).await;
    let second = seed::profile(&pool, uid, &format!("{name}b"), 1, 0).await;
    let first = seed::profile(&pool, uid, &format!("{name}a"), 0, 0).await;
    seed::profile(&pool, uid, &format!("{name}gone"), 2, 1).await;
    seed::profile(&pool, other_uid, &format!("{name}other"), 0, 0).await;

    let r = send(&app, "GET", "/api/me/profiles", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["ok"], true);
    let list = r.body["data"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(json_i(&list[0]["id"]), first);
    assert_eq!(json_i(&list[1]["id"]), second);
    let p = &list[0];
    assert_eq!(p["name"], format!("{name}a"));
    for (k, v) in [
        ("rating", 1500),
        ("points", 120),
        ("rank", 3),
        ("disconnects", 2),
        ("secondsPlayed", 7200),
    ] {
        assert_eq!(json_i(&p[k]), v, "{k}");
    }
}

#[tokio::test]
async fn summary_aggregates_over_all_profiles_only_for_the_user() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let name = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &name).await;
    let (other_uid, _) = register_player(&app, &pool, &unique_name()).await;
    let p1 = seed::profile(&pool, uid, &format!("{name}1"), 0, 0).await;
    let p2 = seed::profile(&pool, uid, &format!("{name}2"), 1, 0).await;
    let foe = seed::profile(&pool, other_uid, &format!("{name}f"), 0, 0).await;

    // p1 home 3-1 (W), p1 away 0-2 (W), p2 home 1-1 (D), p2 away 2-4 (W), p1 home 0-5 (L)
    let games = [
        (p1, true, (3, 1)),
        (p1, false, (0, 2)),
        (p2, true, (1, 1)),
        (p2, false, (2, 4)),
        (p1, true, (0, 5)),
    ];
    for (profile, home, score) in games {
        let m = seed::insert_match(
            &pool,
            &seed::MatchSeed {
                score,
                ..Default::default()
            },
        )
        .await;
        seed::played(&pool, m, profile, home, (0, 0)).await;
        seed::played(&pool, m, foe, !home, (0, 0)).await;
    }

    let r = send(&app, "GET", "/api/me/summary", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    let d = &r.body["data"];
    let got: Vec<i64> = ["played", "won", "drawn", "lost", "goalsFor", "goalsAgainst"]
        .iter()
        .map(|k| json_i(&d[k]))
        .collect();
    // goals for: 3+2+1+4+0 = 10; against: 1+0+1+2+5 = 9
    assert_eq!(got, vec![5, 3, 1, 1, 10, 9]);
}

#[tokio::test]
async fn summary_is_zero_for_a_player_without_matches() {
    let Some((pool, app)) = setup().await else {
        return;
    };
    let (_, cookie) = register_player(&app, &pool, &unique_name()).await;
    let r = send(&app, "GET", "/api/me/summary", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK);
    for k in ["played", "won", "drawn", "lost", "goalsFor", "goalsAgainst"] {
        assert_eq!(json_i(&r.body["data"][k]), 0, "{k}");
    }
}
