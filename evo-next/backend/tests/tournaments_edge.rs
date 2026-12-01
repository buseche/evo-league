//! Bracket byes and serialization of concurrent admin edits.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::tourney::{ctx, id_of, knockout_match, matches_of};

#[tokio::test]
async fn byes_are_persisted_with_their_winners() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(6, 3, 1, 1).await;
    c.play_all_groups(tid).await;
    let r = c.knockout(tid).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    let ko = matches_of(d, "knockout");
    assert_eq!(ko.len(), 3);
    let bye = ko
        .iter()
        .find(|m| m["round"] == 1 && m["awayEntryId"].is_null())
        .expect("a bye slot");
    assert_eq!(bye["winnerEntryId"], bye["homeEntryId"]);
    assert_eq!(bye["status"], "played");
    assert!(bye["homeScore"].is_null());
    let fin = knockout_match(d, 2, 1);
    assert!(fin["homeEntryId"].is_number() || fin["awayEntryId"].is_number());
    // A bye has no opponent, so it cannot be scored.
    assert_eq!(
        c.score(tid, id_of(bye), 1, 0, None).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn sequential_and_concurrent_edits_are_serialized() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(8, 2, 2, 1).await;
    let d = c.detail(tid).await;
    let group = matches_of(&d, "group");
    for m in &group[..2] {
        assert_eq!(
            c.score(tid, id_of(m), 1, 0, None).await.status,
            StatusCode::OK
        );
    }
    let (a, b, x) = (id_of(&group[2]), id_of(&group[3]), id_of(&group[4]));
    let (r1, r2, r3) = tokio::join!(
        c.score(tid, a, 2, 1, None),
        c.score(tid, b, 0, 0, None),
        c.score(tid, x, 3, 3, None)
    );
    for r in [r1, r2, r3] {
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    let played = matches_of(&c.detail(tid).await, "group")
        .iter()
        .filter(|m| m["status"] == "played")
        .count();
    assert_eq!(played, 5);
}

#[tokio::test]
async fn concurrent_knockout_requests_create_one_bracket() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 2, 1, 1).await;
    c.play_all_groups(tid).await;
    let (a, b) = tokio::join!(c.knockout(tid), c.knockout(tid));
    let mut codes = [a.status.as_u16(), b.status.as_u16()];
    codes.sort();
    assert_eq!(codes, [200, 409]);
    assert_eq!(matches_of(&c.detail(tid).await, "knockout").len(), 1);
}
