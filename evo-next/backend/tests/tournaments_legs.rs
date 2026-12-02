//! Two-legged knockout ties, penalties on a level aggregate, two-legged final and third place.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::formats::{count_stage, leg_match, mid, status_of};
use common::tourney::{ctx, Ctx};
use serde_json::{json, Value};

const TWO_LEGS: fn() -> Value = || json!({"knockoutLegs": 2, "finalLegs": 2, "thirdPlace": true});

async fn semis(c: &Ctx) -> (i64, Value) {
    let tid = c.ready_to_advance(4, 2, 2, TWO_LEGS()).await;
    let r = c.advance(tid).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    (tid, r.body["data"].clone())
}

#[tokio::test]
async fn advance_writes_a_row_per_leg_with_swapped_sides_and_a_third_place_slot() {
    let Some(c) = ctx().await else { return };
    let (_, d) = semis(&c).await;
    assert_eq!(count_stage(&d, "knockout"), 6);
    assert_eq!(count_stage(&d, "third_place"), 1);
    let (l1, l2) = (
        leg_match(&d, "knockout", 1, 1, 1),
        leg_match(&d, "knockout", 1, 1, 2),
    );
    assert_eq!(l1["homeEntryId"], l2["awayEntryId"]);
    assert_eq!(l1["awayEntryId"], l2["homeEntryId"]);
    assert!(leg_match(&d, "knockout", 2, 1, 2)["homeEntryId"].is_null());
    assert_eq!(d["ties"].as_array().unwrap().len(), 3);
    assert_eq!(status_of(&d), "knockout");
}

#[tokio::test]
async fn a_tie_advances_only_when_both_legs_are_played() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = semis(&c).await;
    let l1 = leg_match(&d, "knockout", 1, 1, 1);
    let d = c.score_ok(tid, mid(&l1), 2, 0, None).await;
    assert!(leg_match(&d, "knockout", 2, 1, 1)["homeEntryId"].is_null());

    let l2 = leg_match(&d, "knockout", 1, 1, 2);
    let d = c.score_ok(tid, mid(&l2), 1, 0, None).await;
    // Aggregate 2-1 for the leg 1 home entry, who now fills the final's home side.
    let fin = leg_match(&d, "knockout", 2, 1, 1);
    assert_eq!(fin["homeEntryId"], l1["homeEntryId"]);
    let fin2 = leg_match(&d, "knockout", 2, 1, 2);
    assert_eq!(fin2["awayEntryId"], l1["homeEntryId"]);
    let tie = &d["ties"][0];
    assert_eq!(
        (tie["homeAggregate"].clone(), tie["awayAggregate"].clone()),
        (2.into(), 1.into())
    );
}

#[tokio::test]
async fn level_aggregate_needs_penalties_on_the_second_leg() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = semis(&c).await;
    let l1 = leg_match(&d, "knockout", 1, 1, 1);
    let l2 = leg_match(&d, "knockout", 1, 1, 2);
    c.score_ok(tid, mid(&l1), 1, 1, None).await;
    let r = c.score(tid, mid(&l2), 1, 1, None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    // "home" on leg 2 is the tie's away entry.
    let d = c.score_ok(tid, mid(&l2), 1, 1, Some("home")).await;
    let fin = leg_match(&d, "knockout", 2, 1, 1);
    assert_eq!(fin["homeEntryId"], l1["awayEntryId"]);
}

#[tokio::test]
async fn full_tournament_with_two_legged_final_and_third_place_builds_the_podium() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = semis(&c).await;
    for slot in [1, 2] {
        for leg in [1, 2] {
            let m = leg_match(&d, "knockout", 1, slot, leg);
            // Leg 2 flips the sides, so (0, 1) keeps the same entry winning both legs.
            let (h, a) = if leg == 1 { (1, 0) } else { (0, 1) };
            let d2 = c.score_ok(tid, mid(&m), h, a, None).await;
            assert_eq!(status_of(&d2), "knockout");
        }
    }
    let d = c.detail(tid).await;
    let tp = leg_match(&d, "third_place", 1, 1, 1);
    assert!(!tp["homeEntryId"].is_null() && !tp["awayEntryId"].is_null());

    let (f1, f2) = (
        leg_match(&d, "knockout", 2, 1, 1),
        leg_match(&d, "knockout", 2, 1, 2),
    );
    c.score_ok(tid, mid(&f1), 0, 1, None).await;
    let d = c.score_ok(tid, mid(&f2), 1, 0, None).await;
    // Aggregate 2-0 for the leg 1 away entry; third place still open.
    assert_eq!(status_of(&d), "knockout");
    assert!(d["champion"].is_null());

    let r = c.score(tid, mid(&tp), 2, 2, None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let d = c.score_ok(tid, mid(&tp), 2, 2, Some("away")).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["champion"], f1["awayEntryId"]);
    assert_eq!(d["podium"]["first"], f1["awayEntryId"]);
    assert_eq!(d["podium"]["second"], f1["homeEntryId"]);
    assert_eq!(d["podium"]["third"], tp["awayEntryId"]);
    assert_eq!(d["thirdPlace"]["winnerEntryId"], tp["awayEntryId"]);
}

#[tokio::test]
async fn correcting_leg_one_flips_the_winner_until_the_next_tie_is_played() {
    let Some(c) = ctx().await else { return };
    let (tid, d) = semis(&c).await;
    let l1 = leg_match(&d, "knockout", 1, 1, 1);
    let l2 = leg_match(&d, "knockout", 1, 1, 2);
    c.score_ok(tid, mid(&l1), 1, 0, None).await;
    c.score_ok(tid, mid(&l2), 0, 0, None).await;
    let d = c.score_ok(tid, mid(&l1), 0, 3, None).await;
    let fin = leg_match(&d, "knockout", 2, 1, 1);
    assert_eq!(fin["homeEntryId"], l1["awayEntryId"]);

    for (leg, (h, a)) in [(1, (1, 0)), (2, (0, 1))] {
        let m = leg_match(&d, "knockout", 1, 2, leg);
        c.score_ok(tid, mid(&m), h, a, None).await;
    }
    c.score_ok(tid, mid(&fin), 1, 0, None).await;
    let r = c.score(tid, mid(&l1), 5, 0, None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn single_leg_third_place_after_single_leg_semis() {
    let Some(c) = ctx().await else { return };
    let tid = c
        .ready_to_advance(4, 2, 2, json!({"thirdPlace": true}))
        .await;
    let d = c.advance(tid).await.body["data"].clone();
    assert_eq!(count_stage(&d, "knockout"), 3);
    for slot in [1, 2] {
        let m = leg_match(&d, "knockout", 1, slot, 1);
        c.score_ok(tid, mid(&m), 1, 0, None).await;
    }
    let d = c.detail(tid).await;
    let fin = leg_match(&d, "knockout", 2, 1, 1);
    c.score_ok(tid, mid(&fin), 1, 0, None).await;
    assert_eq!(status_of(&c.detail(tid).await), "knockout");
    let tp = leg_match(&d, "third_place", 1, 1, 1);
    let d = c.score_ok(tid, mid(&tp), 3, 1, None).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["podium"]["third"], tp["homeEntryId"]);
}
