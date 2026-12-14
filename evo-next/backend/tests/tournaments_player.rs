//! Player-facing tournament reads: list, detail shape, my tournaments, auth and 404s.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::send;
use common::tourney::ctx;
use serde_json::Value;

fn keys(v: &Value) -> Vec<&str> {
    let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    k.sort();
    k
}

#[tokio::test]
async fn player_routes_require_login() {
    let Some(c) = ctx().await else { return };
    for uri in [
        "/api/tournaments",
        "/api/tournaments/1",
        "/api/me/tournaments",
    ] {
        let r = send(&c.app, "GET", uri, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[tokio::test]
async fn list_is_newest_first_with_entry_counts() {
    let Some(c) = ctx().await else { return };
    let older = c.create(2, 2, 1, None).await;
    let newer = c.create(1, 2, 2, Some("2026-12-24T20:30:00Z")).await;
    let ids = c.new_players(3).await;
    c.set_entries(newer, &ids).await;

    let r = c.user_req("GET", "/api/tournaments", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["ok"], true);
    let items = r.body["data"].as_array().unwrap();
    let pos = |id: i64| items.iter().position(|t| t["id"] == id).unwrap();
    assert!(pos(newer) < pos(older));
    let t = &items[pos(newer)];
    assert_eq!(
        keys(t),
        vec![
            "entryCount",
            "finalFormat",
            "finalLeagueLegs",
            "finalLegs",
            "groupLegs",
            "groupStage",
            "id",
            "knockoutLegs",
            "name",
            "numGroups",
            "patchId",
            "patchName",
            "qualifiersPerGroup",
            "startsAt",
            "status",
            "thirdPlace"
        ]
    );
    assert_eq!(t["entryCount"], 3);
    assert_eq!(t["startsAt"], "2026-12-24T20:30:00Z");
    assert_eq!(items[pos(older)]["entryCount"], 0);
}

#[tokio::test]
async fn detail_has_the_contract_shape() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 1, 2, 1).await;
    let d = c.detail(tid).await;
    assert_eq!(
        keys(&d),
        vec![
            "champion",
            "entries",
            "finalStandings",
            "matches",
            "podium",
            "standings",
            "thirdPlace",
            "ties",
            "tournament"
        ]
    );
    assert_eq!(
        keys(&d["entries"][0]),
        vec![
            "emblemVersion",
            "groupLabel",
            "id",
            "playerId",
            "playerName",
            "seed",
            "teamIndex",
            "teamName"
        ]
    );
    assert_eq!(
        keys(&d["matches"][0]),
        vec![
            "awayEntryId",
            "awayScore",
            "groupLabel",
            "homeEntryId",
            "homeScore",
            "id",
            "leg",
            "playedAt",
            "round",
            "slot",
            "source",
            "stage",
            "status",
            "winnerEntryId"
        ]
    );
    assert_eq!(d["matches"][0]["groupLabel"], "A");
    assert_eq!(
        keys(&d["standings"]["A"][0]),
        vec!["drawn", "entryId", "ga", "gd", "gf", "lost", "played", "points", "position", "won"]
    );
    assert!(d["champion"].is_null());
}

#[tokio::test]
async fn missing_tournament_is_404_problem_json() {
    let Some(c) = ctx().await else { return };
    for uri in [
        "/api/tournaments/999999999",
        "/api/tournaments/abc",
        "/api/tournaments/0",
    ] {
        let r = c.user_req("GET", uri, None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(r.body["status"], 404);
    }
}

#[tokio::test]
async fn my_tournaments_lists_only_where_i_have_an_entry() {
    let Some(c) = ctx().await else { return };
    let mut ids = c.new_players(3).await;
    ids.push(c.user_id);
    let joined = c.create(2, 1, 1, None).await;
    c.set_entries(joined, &ids).await;
    let other = c.create(2, 1, 1, None).await;
    c.set_entries(other, &ids[..3]).await;

    let r = c.user_req("GET", "/api/me/tournaments", None).await;
    assert_eq!(r.status, StatusCode::OK);
    let items = r.body["data"].as_array().unwrap();
    assert!(items.iter().all(|t| t["id"] != other));
    let mine = items.iter().find(|t| t["id"] == joined).unwrap();
    assert_eq!(
        keys(mine),
        vec!["groupLabel", "id", "myEntryId", "name", "status"]
    );
    assert_eq!(mine["status"], "draft");
    assert!(mine["groupLabel"].is_null());

    assert_eq!(c.draw(joined, "seeded").await.status, StatusCode::OK);
    let r = c.user_req("GET", "/api/me/tournaments", None).await;
    let mine = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == joined)
        .unwrap()
        .clone();
    assert_eq!(mine["status"], "groups");
    assert!(mine["groupLabel"].is_string());
    let d = c.detail(joined).await;
    let entry = d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["playerId"] == c.user_id)
        .unwrap();
    assert_eq!(mine["myEntryId"], entry["id"]);
}
