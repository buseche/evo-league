//! Manual team rename and its survival across re-imports (gated by TEST_DATABASE_URL).

mod common;

use axum::http::StatusCode;
use common::patches::teams_json;
use common::tourney::ctx;
use serde_json::json;

fn url(pid: i64, index: i64) -> String {
    format!("/api/admin/patches/{pid}/teams/{index}")
}

#[tokio::test]
async fn rename_updates_team_and_marks_it() {
    let Some(c) = ctx().await else { return };
    let (pid, _) = c.new_patch(&[(0, "Brazil"), (1, "Other")]).await;
    let r = c
        .admin_req(
            "PUT",
            &url(pid, 0),
            Some(json!({"name": "  Bolivia ", "abbr": "BOL"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(
        (d["index"].as_i64(), d["name"].as_str(), d["abbr"].as_str()),
        (Some(0), Some("Bolivia"), Some("BOL"))
    );
    assert_eq!(
        (d["kind"].as_str(), d["renamed"].as_bool()),
        (Some("club"), Some(true))
    );
    let teams = c.patch_teams(pid).await.body["data"].clone();
    assert_eq!(teams[0]["renamed"], true);
    assert_eq!(teams[1]["renamed"], false);
    let keep = c
        .admin_req("PUT", &url(pid, 1), Some(json!({"name": "Renamed"})))
        .await;
    assert_eq!(keep.body["data"]["abbr"], "ABC");
}

#[tokio::test]
async fn rename_errors() {
    let Some(c) = ctx().await else { return };
    let (pid, _) = c.new_patch(&[(1, "A")]).await;
    let put = |uri: String, body: serde_json::Value| {
        let c = &c;
        async move { c.admin_req("PUT", &uri, Some(body)).await.status }
    };
    assert_eq!(
        put(url(pid, 99), json!({"name": "X"})).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(url(999_999_999, 1), json!({"name": "X"})).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(url(pid, -1), json!({"name": "X"})).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(url(pid, 1), json!({"name": "  "})).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        put(url(pid, 1), json!({"name": "x".repeat(97)})).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        put(url(pid, 1), json!({"name": "X", "abbr": "y".repeat(17)})).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        put(url(pid, 1), json!({"abbr": "Z"})).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(c.patch_teams(pid).await.body["data"][0]["name"], "A");
}

#[tokio::test]
async fn renames_survive_reimport_and_reach_tournament_detail() {
    let Some(c) = ctx().await else { return };
    let (pid, name) = c.new_patch(&[(0, "Brazil"), (1, "Peru")]).await;
    c.admin_req(
        "PUT",
        &url(pid, 0),
        Some(json!({"name": "Bolivia", "abbr": "BOL"})),
    )
    .await;
    let tid = c.create_with_patch(Some(pid)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let p = c.new_players(1).await;
    let body = json!({"entries": [{"playerId": p[0], "teamIndex": 0}]});
    c.admin_req(
        "PUT",
        &format!("/api/admin/tournaments/{tid}/entries"),
        Some(body),
    )
    .await;
    assert_eq!(c.detail(tid).await["entries"][0]["teamName"], "Bolivia");
    let r = c
        .import(
            "json",
            &name,
            teams_json(&[(0, "Brazil"), (1, "Peru FC"), (2, "New")]),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let teams = c.patch_teams(pid).await.body["data"].clone();
    let by = |i: i64| {
        teams
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["index"] == i)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (
            by(0)["name"].clone(),
            by(0)["abbr"].clone(),
            by(0)["renamed"].clone()
        ),
        (json!("Bolivia"), json!("BOL"), json!(true))
    );
    assert_eq!(
        (by(1)["name"].clone(), by(1)["renamed"].clone()),
        (json!("Peru FC"), json!(false))
    );
    assert_eq!(by(2)["name"], "New");
    assert_eq!(c.detail(tid).await["entries"][0]["teamName"], "Bolivia");
}
