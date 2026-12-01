//! Patch integration of tournaments: creation, entries with teams, detail shape, delete/replace
//! guards (gated by TEST_DATABASE_URL).

mod common;

use axum::http::StatusCode;
use common::patches::teams_json;
use common::tourney::ctx;
use serde_json::json;

#[tokio::test]
async fn create_with_patch_exposes_patch_in_list_and_detail() {
    let Some(c) = ctx().await else { return };
    let (pid, name) = c.new_patch(&[(1, "A")]).await;
    let r = c.create_with_patch(Some(pid)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let tid = r.body["data"]["id"].as_i64().unwrap();
    assert_eq!(
        (
            r.body["data"]["patchId"].as_i64(),
            r.body["data"]["patchName"].as_str()
        ),
        (Some(pid), Some(name.as_str()))
    );
    let detail = c.detail(tid).await;
    assert_eq!(detail["tournament"]["patchName"], name);
    let list = c.user_req("GET", "/api/tournaments", None).await;
    let row = list.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tid)
        .unwrap()
        .clone();
    assert_eq!(row["patchName"], name);
    let plain = c.create_with_patch(None).await;
    assert_eq!(plain.body["data"]["patchId"], json!(null));
    assert_eq!(plain.body["data"]["patchName"], json!(null));
    assert_eq!(
        c.create_with_patch(Some(999_999_999)).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

async fn put_entries(c: &common::tourney::Ctx, tid: i64, body: serde_json::Value) -> common::Reply {
    c.admin_req(
        "PUT",
        &format!("/api/admin/tournaments/{tid}/entries"),
        Some(body),
    )
    .await
}

#[tokio::test]
async fn entries_with_teams_show_team_names_and_keep_order() {
    let Some(c) = ctx().await else { return };
    let (pid, _) = c.new_patch(&[(1, "Boca"), (2, "River")]).await;
    let tid = c.create_with_patch(Some(pid)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let p = c.new_players(3).await;
    let body = json!({"entries": [
        {"playerId": p[2], "teamIndex": 2}, {"playerId": p[0], "teamIndex": 1}, {"playerId": p[1]}]});
    let r = put_entries(&c, tid, body).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let e = c.detail(tid).await["entries"].clone();
    assert_eq!(e[0]["playerId"], p[2]);
    assert_eq!(
        (e[0]["teamIndex"].as_i64(), e[0]["teamName"].as_str()),
        (Some(2), Some("River"))
    );
    assert_eq!(e[1]["teamName"], "Boca");
    assert_eq!(
        (e[2]["teamIndex"].clone(), e[2]["teamName"].clone()),
        (json!(null), json!(null))
    );
    let legacy = put_entries(&c, tid, json!({"playerIds": [p[0], p[1]]})).await;
    assert_eq!(legacy.status, StatusCode::OK);
    assert_eq!(legacy.body["data"]["entries"][0]["teamName"], json!(null));
}

#[tokio::test]
async fn team_rules_are_422() {
    let Some(c) = ctx().await else { return };
    let (pid, _) = c.new_patch(&[(1, "Boca"), (2, "River")]).await;
    let tid = c.create_with_patch(Some(pid)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let bare = c.create(2, 2, 1, None).await;
    let p = c.new_players(2).await;
    let dup = put_entries(
        &c,
        tid,
        json!({"entries": [
        {"playerId": p[0], "teamIndex": 1}, {"playerId": p[1], "teamIndex": 1}]}),
    )
    .await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(dup.body["detail"].as_str().unwrap().contains("team 1"));
    let outside = put_entries(
        &c,
        tid,
        json!({"entries": [{"playerId": p[0], "teamIndex": 77}]}),
    )
    .await;
    assert_eq!(outside.status, StatusCode::UNPROCESSABLE_ENTITY);
    let nopatch = put_entries(
        &c,
        bare,
        json!({"entries": [{"playerId": p[0], "teamIndex": 1}]}),
    )
    .await;
    assert_eq!(nopatch.status, StatusCode::UNPROCESSABLE_ENTITY);
    let both = put_entries(&c, tid, json!({"entries": [], "playerIds": []})).await;
    assert_eq!(both.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(c.detail(tid).await["entries"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn delete_is_blocked_while_a_tournament_uses_the_patch() {
    let Some(c) = ctx().await else { return };
    let (pid, _) = c.new_patch(&[(1, "A")]).await;
    let tid = c.create_with_patch(Some(pid)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let uri = format!("/api/admin/patches/{pid}");
    assert_eq!(
        c.admin_req("DELETE", &uri, None).await.status,
        StatusCode::CONFLICT
    );
    c.admin_req("DELETE", &format!("/api/admin/tournaments/{tid}"), None)
        .await;
    assert_eq!(
        c.admin_req("DELETE", &uri, None).await.status,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn replace_dropping_a_referenced_team_conflicts_and_changes_nothing() {
    let Some(c) = ctx().await else { return };
    let (pid, name) = c
        .new_patch(&[(1, "Boca"), (2, "River"), (3, "Spare")])
        .await;
    let tid = c.create_with_patch(Some(pid)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let p = c.new_players(1).await;
    put_entries(
        &c,
        tid,
        json!({"entries": [{"playerId": p[0], "teamIndex": 2}]}),
    )
    .await;
    let drops = c
        .import("json", &name, teams_json(&[(1, "Boca"), (3, "Spare")]))
        .await;
    assert_eq!(drops.status, StatusCode::CONFLICT, "{:?}", drops.body);
    assert!(drops.body["detail"].as_str().unwrap().contains("team 2"));
    assert_eq!(
        c.patch_teams(pid).await.body["data"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let keeps = c
        .import("json", &name, teams_json(&[(2, "River FC"), (3, "Spare")]))
        .await;
    assert_eq!(keeps.status, StatusCode::CREATED, "{:?}", keeps.body);
    assert_eq!(c.detail(tid).await["entries"][0]["teamName"], "River FC");
}
