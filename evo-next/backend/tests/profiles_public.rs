//! GET /api/players/{id}: session-only, and even then it may expose only the username and stats.

mod common;

use axum::http::StatusCode;
use common::profiles::{full_profile_body, keys, sorted};
use common::seed::{self, MatchSeed};
use common::tourney::ctx;
use common::{send, unique_name};
use serde_json::json;

async fn play(c: &common::tourney::Ctx, home: i64, away: i64, score: (i32, i32), parts: i32) {
    let id = seed::insert_match(
        &c.pool,
        &MatchSeed {
            score,
            participants: parts,
            ..Default::default()
        },
    )
    .await;
    seed::played(&c.pool, id, home, true, (0, 0)).await;
    seed::played(&c.pool, id, away, false, (0, 0)).await;
}

#[tokio::test]
async fn member_json_has_exactly_the_allowed_keys_and_no_private_data() {
    let Some(c) = ctx().await else { return };
    let (id, cookie) = c.session_player().await;
    let alias = format!("al{}", &unique_name()[..8]);
    let mut body = full_profile_body();
    body["alias"] = json!(alias);
    assert_eq!(c.put_profile(&cookie, body).await.status, StatusCode::OK);
    seed::profile(&c.pool, id, &unique_name(), 0, 0).await;
    sqlx::query("INSERT INTO weblm_awards (type, playerId, leagueId, profileImage, titleText) VALUES ('B', ?, 0, 'x.gif', 'Secret award')")
        .bind(id)
        .execute(&c.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO six_history (playerId, profileId, season, position) VALUES (?, 1, 3, 1)",
    )
    .bind(id)
    .execute(&c.pool)
    .await
    .unwrap();

    // Authenticated non-owner: still only the stats view.
    let r = c.public_player(id).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let data = &r.body["data"];
    assert_eq!(
        keys(data),
        sorted(&["id", "name", "sixProfiles", "tournamentRecord"])
    );
    let sp = &data["sixProfiles"][0];
    assert_eq!(
        keys(sp),
        sorted(&["name", "points", "rating", "season", "total"])
    );
    let stat_keys = sorted(&[
        "disconnects",
        "drawn",
        "dcPercent",
        "games",
        "lost",
        "winPercent",
        "won",
    ]);
    assert_eq!(keys(&sp["season"]), stat_keys);
    assert_eq!(keys(&sp["total"]), stat_keys);
    assert_eq!(
        keys(&data["tournamentRecord"]),
        sorted(&["drawn", "entered", "lost", "played", "won"])
    );
    let raw = r.body.to_string();
    for secret in [
        alias.as_str(),
        "Zizou",
        "hola",
        "Spain",
        "France",
        "Secret award",
        "avatar",
    ] {
        assert!(!raw.contains(secret), "member body leaks {secret}: {raw}");
    }
}

#[tokio::test]
async fn player_page_requires_a_session() {
    let Some(c) = ctx().await else { return };
    let (id, _) = c.session_player().await;
    for uri in [format!("/api/players/{id}"), "/api/players/abc".to_string()] {
        let r = send(&c.app, "GET", &uri, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[tokio::test]
async fn unknown_malformed_and_unapproved_ids_are_404() {
    let Some(c) = ctx().await else { return };
    let pending = seed::insert_player(&c.pool, &unique_name(), "no").await;
    for uri in [
        "/api/players/999999999".to_string(),
        "/api/players/abc".to_string(),
        "/api/players/0".to_string(),
        format!("/api/players/{pending}"),
    ] {
        let r = send(&c.app, "GET", &uri, None, Some(&c.user)).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{uri}");
    }
}

#[tokio::test]
async fn avatar_of_another_player_is_not_publicly_served() {
    let Some(c) = ctx().await else { return };
    let (id, cookie) = c.session_player().await;
    assert_eq!(
        c.put_avatar(&cookie, common::profiles::png(), common::profiles::OCTET)
            .await
            .status,
        StatusCode::OK
    );
    let r =
        common::profiles::get_raw(&c.app, &format!("/api/players/{id}/avatar"), None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn six_stats_combine_season_matches_and_history() {
    let Some(c) = ctx().await else { return };
    let (id, _) = c.session_player().await;
    let (opp, _) = c.session_player().await;
    let name = unique_name();
    let me = seed::insert_profile(&c.pool, id, &name, 0, 0, (1600, 250, 1, 4, 100)).await;
    let rival = seed::profile(&c.pool, opp, &unique_name(), 0, 0).await;
    play(&c, me, rival, (2, 0), 2).await; // win at home
    play(&c, me, rival, (1, 1), 2).await; // draw
    play(&c, rival, me, (3, 1), 2).await; // loss away
    play(&c, me, rival, (5, 0), 4).await; // team game, ignored
    sqlx::query("INSERT INTO six_history (playerId, profileId, season, position, wins, losses, draws, DC) VALUES (?, ?, 0, 9, 10, 5, 3, 2)")
        .bind(id)
        .bind(me)
        .execute(&c.pool)
        .await
        .unwrap();

    let r = c.public_player(id).await;
    let p = &r.body["data"]["sixProfiles"][0];
    assert_eq!(p["name"], name);
    assert_eq!(
        (p["points"].as_i64(), p["rating"].as_i64()),
        (Some(250), Some(1600))
    );
    let s = &p["season"];
    assert_eq!(
        (
            s["won"].as_i64(),
            s["drawn"].as_i64(),
            s["lost"].as_i64(),
            s["disconnects"].as_i64()
        ),
        (Some(1), Some(1), Some(1), Some(4))
    );
    assert_eq!(s["games"], 7);
    let t = &p["total"];
    assert_eq!(
        (
            t["won"].as_i64(),
            t["drawn"].as_i64(),
            t["lost"].as_i64(),
            t["disconnects"].as_i64()
        ),
        (Some(11), Some(4), Some(6), Some(6))
    );
    assert_eq!(t["games"], 27);
    assert!((t["winPercent"].as_f64().unwrap() - 40.74).abs() < 0.01);
    assert!((t["dcPercent"].as_f64().unwrap() - 22.22).abs() < 0.01);
}

#[tokio::test]
async fn deleted_profiles_are_hidden_and_zero_games_do_not_divide_by_zero() {
    let Some(c) = ctx().await else { return };
    let (id, _) = c.session_player().await;
    seed::insert_profile(&c.pool, id, &unique_name(), 0, 0, (1500, 0, 0, 0, 0)).await;
    seed::profile(&c.pool, id, &unique_name(), 1, 1).await;
    let r = c.public_player(id).await;
    let list = r.body["data"]["sixProfiles"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["season"]["games"], 0);
    assert_eq!(list[0]["season"]["winPercent"], 0.0);
    assert_eq!(list[0]["total"]["dcPercent"], 0.0);
}

#[tokio::test]
async fn tournament_record_counts_entries_and_played_matches() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(2, 1, 2, json!({"finalFormat": "none"}))
        .await;
    let d = c.detail(tid).await;
    let entry = d["entries"][0].clone();
    let player = entry["playerId"].as_i64().unwrap() as i32;
    let r = c.public_player(player).await;
    let rec = &r.body["data"]["tournamentRecord"];
    assert_eq!(rec["entered"], 1);
    assert_eq!(rec["played"], 1);
    assert_eq!(
        rec["won"].as_i64().unwrap()
            + rec["drawn"].as_i64().unwrap()
            + rec["lost"].as_i64().unwrap(),
        1
    );
    let none = c.public_player(c.user_id).await;
    assert_eq!(none.body["data"]["tournamentRecord"]["entered"], 0);
}

#[tokio::test]
async fn played_tournament_matches_without_scores_are_not_losses() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(2, 1, 2, json!({"finalFormat": "none"}))
        .await;
    let d = c.detail(tid).await;
    let player = d["entries"][0]["playerId"].as_i64().unwrap() as i32;
    sqlx::query("UPDATE evo_tournament_matches SET home_score = NULL, away_score = NULL WHERE tournament_id = ?")
        .bind(tid)
        .execute(&c.pool)
        .await
        .unwrap();
    let rec = c.public_player(player).await.body["data"]["tournamentRecord"].clone();
    assert_eq!(rec["entered"], 1);
    assert_eq!(
        (rec["played"].as_i64(), rec["lost"].as_i64()),
        (Some(0), Some(0))
    );
}
