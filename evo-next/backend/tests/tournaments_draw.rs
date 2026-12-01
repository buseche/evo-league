//! Group draw: labels, fixture counts, seeding and rejections.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::tourney::{ctx, id_of, matches_of};

#[tokio::test]
async fn draw_builds_groups_and_fixtures() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(8, 2, 2, 1).await;
    let d = c.detail(tid).await;
    assert_eq!(d["tournament"]["status"], "groups");
    let labels: Vec<&str> = d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["groupLabel"].as_str().unwrap())
        .collect();
    assert_eq!(labels.iter().filter(|l| **l == "A").count(), 4);
    assert_eq!(labels.iter().filter(|l| **l == "B").count(), 4);
    let group = matches_of(&d, "group");
    assert_eq!(group.len(), 12);
    assert!(group.iter().all(|m| m["status"] == "pending"
        && m["source"].is_null()
        && m["winnerEntryId"].is_null()));
    // Seeded snake: seeds 1,4,5,8 land in A.
    let seed_of_a: Vec<i64> = d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["groupLabel"] == "A")
        .map(|e| e["seed"].as_i64().unwrap())
        .collect();
    assert_eq!(seed_of_a, vec![1, 4, 5, 8]);
    // Zero-game entries are listed in standings for every group.
    assert_eq!(d["standings"]["A"].as_array().unwrap().len(), 4);
    assert_eq!(d["standings"]["B"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn double_round_robin_doubles_fixtures() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(8, 2, 2, 2).await;
    let d = c.detail(tid).await;
    assert_eq!(matches_of(&d, "group").len(), 24);
    let ids: std::collections::HashSet<i64> = matches_of(&d, "group").iter().map(id_of).collect();
    assert_eq!(ids.len(), 24);
}

#[tokio::test]
async fn random_draw_assigns_every_entry() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let ids = c.new_players(6).await;
    c.set_entries(tid, &ids).await;
    let r = c.draw(tid, "random").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let entries = r.body["data"]["entries"].as_array().unwrap().clone();
    assert!(entries.iter().all(|e| e["groupLabel"].is_string()));
    assert_eq!(matches_of(&r.body["data"], "group").len(), 6);
}

#[tokio::test]
async fn draw_rejects_too_few_players_bad_mode_and_redraw() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let ids = c.new_players(3).await;
    c.set_entries(tid, &ids).await;
    assert_eq!(
        c.draw(tid, "random").await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        c.draw(tid, "chaos").await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(c.detail(tid).await["tournament"]["status"], "draft");

    let (drawn, _) = c.drawn(4, 2, 1, 1).await;
    assert_eq!(c.draw(drawn, "random").await.status, StatusCode::CONFLICT);
    assert_eq!(
        c.set_entries(drawn, &ids).await.status,
        StatusCode::CONFLICT
    );
    assert_eq!(
        c.draw(999_999_999, "random").await.status,
        StatusCode::NOT_FOUND
    );
}
