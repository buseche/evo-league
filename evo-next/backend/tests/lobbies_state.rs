//! Reorder, running snapshot, pending diff and import-running (gated by TEST_DATABASE_URL).

mod common;

use axum::http::StatusCode;
use common::lobbies::names;
use common::tourney::ctx;
use serde_json::json;

async fn order(c: &common::tourney::Ctx, ids: &[i64]) -> common::Reply {
    c.admin_req("PUT", "/api/admin/lobbies/order", Some(json!({"ids": ids})))
        .await
}

#[tokio::test]
async fn reorder_rewrites_positions() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let (a, b, d) = (
        c.lobby_id("A1").await,
        c.lobby_id("B1").await,
        c.lobby_id("C1").await,
    );
    let r = order(&c, &[d, a, b]).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let lobbies = &r.body["data"]["lobbies"];
    assert_eq!(names(lobbies), ["C1", "A1", "B1"]);
    let positions: Vec<i64> = lobbies
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["position"].as_i64().unwrap())
        .collect();
    assert_eq!(positions, [0, 1, 2]);
    assert_eq!(names(&c.overview().await["lobbies"]), ["C1", "A1", "B1"]);
}

#[tokio::test]
async fn reorder_rejects_wrong_id_sets() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let (a, b) = (c.lobby_id("A1").await, c.lobby_id("B1").await);
    for bad in [
        vec![a],
        vec![a, a],
        vec![a, b, b],
        vec![a, b + 1000],
        vec![],
    ] {
        let r = order(&c, &bad).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
    }
    assert_eq!(names(&c.overview().await["lobbies"]), ["A1", "B1"]);
}

#[tokio::test]
async fn empty_config_reports_running_without_pending() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    c.seed_active(0, "Yaml One", "open", 1, 1).await;
    let o = c.overview().await;
    assert_eq!(o["pending"], false);
    assert_eq!(o["lobbies"], json!([]));
    assert_eq!(o["restartConfigured"], false);
    assert_eq!(o["runningStartedAt"], "2026-03-04T05:06:07Z");
    assert_eq!(
        o["running"][0],
        json!({"position":0,"name":"Yaml One","type":"open","showMatches":true,
               "checkRosterHash":true,"source":"db"})
    );
}

#[tokio::test]
async fn nothing_running_gives_null_started_at() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let o = c.overview().await;
    assert_eq!(o["running"], json!([]));
    assert_eq!(o["runningStartedAt"], json!(null));
    assert_eq!(o["pending"], false);
}

#[tokio::test]
async fn pending_tracks_differences_from_the_running_list() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let a = c.lobby_id("A1").await;
    let b = c.lobby_id("B1").await;
    assert_eq!(c.overview().await["pending"], true, "nothing running yet");
    c.seed_active(0, "A1", "open", 1, 1).await;
    c.seed_active(1, "B1", "open", 1, 1).await;
    assert_eq!(c.overview().await["pending"], false);
    let flip = json!({"name": "A1", "type": "open", "showMatches": false});
    c.admin_req("PUT", &format!("/api/admin/lobbies/{a}"), Some(flip))
        .await;
    assert_eq!(c.overview().await["pending"], true);
    let back = json!({"name": "A1", "type": "open"});
    c.admin_req("PUT", &format!("/api/admin/lobbies/{a}"), Some(back))
        .await;
    assert_eq!(c.overview().await["pending"], false);
    order(&c, &[b, a]).await;
    assert_eq!(c.overview().await["pending"], true);
}

#[tokio::test]
async fn import_running_copies_the_snapshot_in_order() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    // Non-contiguous positions must come out compacted.
    c.seed_active(5, "Second", "A,3B", 0, 1).await;
    c.seed_active(2, "First", "noStats", 1, 0).await;
    let r = c
        .admin_req("POST", "/api/admin/lobbies/import-running", None)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let lobbies = &r.body["data"]["lobbies"];
    assert_eq!(names(lobbies), ["First", "Second"]);
    assert_eq!(lobbies[0]["position"], 0);
    assert_eq!(lobbies[1]["position"], 1);
    assert_eq!(lobbies[1]["type"], "A,3B");
    assert_eq!(
        (
            lobbies[1]["showMatches"].clone(),
            lobbies[1]["checkRosterHash"].clone()
        ),
        (json!(false), json!(true))
    );
    assert_eq!(r.body["data"]["pending"], false);
}

#[tokio::test]
async fn import_running_conflicts() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let empty = c
        .admin_req("POST", "/api/admin/lobbies/import-running", None)
        .await;
    assert_eq!(empty.status, StatusCode::CONFLICT);
    assert!(empty.body["detail"]
        .as_str()
        .unwrap()
        .contains("nothing running"));
    c.seed_active(0, "X", "open", 1, 1).await;
    c.lobby_id("Configured").await;
    let full = c
        .admin_req("POST", "/api/admin/lobbies/import-running", None)
        .await;
    assert_eq!(full.status, StatusCode::CONFLICT);
    assert_eq!(names(&c.overview().await["lobbies"]), ["Configured"]);
}
