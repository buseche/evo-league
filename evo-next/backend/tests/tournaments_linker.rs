//! Auto-linker: Sixserver games resolve pending fixtures. link_once scans every tournament in
//! the database, so tests in this file run one at a time (LOCK) to keep counts meaningful.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use common::seed::{self, MatchSeed};
use common::sixgame::{duel, fmt_utc, game, now, six_link, Duel};
use common::tourney::{ctx, id_of, matches_of};
use common::unique_name;
use evo_next::tournaments::linker::link_once;
use serde_json::Value;
use tokio::sync::Mutex;

static LOCK: Mutex<()> = Mutex::const_new(());

fn fixture_player_index(c: &Value, d: &Duel, side: &str) -> usize {
    let entry = c["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == side_entry(c, side))
        .unwrap();
    d.players
        .iter()
        .position(|p| entry["playerId"] == *p)
        .unwrap()
}

fn side_entry(detail: &Value, side: &str) -> Value {
    matches_of(detail, "group")[0][side].clone()
}

#[tokio::test]
async fn links_a_1v1_to_its_fixture_and_maps_scores() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 1, None).await;
    let det = c.detail(d.tid).await;
    let fx = matches_of(&det, "group")[0].clone();
    let h = fixture_player_index(&det, &d, "homeEntryId");
    let a = fixture_player_index(&det, &d, "awayEntryId");
    let six = game(&c, &d, h, a, (3, 1), now() + 2, 2).await;

    assert!(link_once(&c.pool).await.unwrap() >= 1);
    let after = c.detail(d.tid).await;
    let m = matches_of(&after, "group")[0].clone();
    assert_eq!(
        (m["status"].clone(), m["source"].clone()),
        ("played".into(), "auto".into())
    );
    assert_eq!(
        (m["homeScore"].clone(), m["awayScore"].clone()),
        (3.into(), 1.into())
    );
    assert_eq!(six_link(&c, id_of(&fx)).await, Some(six));
    assert!(m["playedAt"].as_str().unwrap().ends_with('Z'));
    assert_eq!(after["standings"]["A"][0]["entryId"], fx["homeEntryId"]);
}

#[tokio::test]
async fn swapped_home_away_still_links_with_aligned_scores() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 1, None).await;
    let det = c.detail(d.tid).await;
    let h = fixture_player_index(&det, &d, "homeEntryId");
    let a = fixture_player_index(&det, &d, "awayEntryId");
    // The fixture's away player was the Sixserver home side and won 4-2.
    game(&c, &d, a, h, (4, 2), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    let m = matches_of(&c.detail(d.tid).await, "group")[0].clone();
    assert_eq!(
        (m["homeScore"].clone(), m["awayScore"].clone()),
        (2.into(), 4.into())
    );
    assert_eq!(m["source"], "auto");
}

#[tokio::test]
async fn ignores_2v2_strangers_and_games_before_the_tournament() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 1, None).await;
    let stranger = c.new_players(1).await[0];
    let sp = seed::profile(
        &c.pool,
        stranger,
        &format!("{}s", &unique_name()[..12]),
        0,
        0,
    )
    .await;
    // numParticipants != 2 (a 2v2 stored with only these two rows).
    game(&c, &d, 0, 1, (1, 0), now() + 2, 4).await;
    // One side is not an entry player.
    let foreign = seed::insert_match(
        &c.pool,
        &MatchSeed {
            played_at: now() + 2,
            ..Default::default()
        },
    )
    .await;
    seed::played(&c.pool, foreign, d.profiles[0], true, (0, 0)).await;
    seed::played(&c.pool, foreign, sp, false, (0, 0)).await;
    // Played before the tournament existed.
    game(&c, &d, 0, 1, (1, 0), now() - 7200, 2).await;
    link_once(&c.pool).await.unwrap();
    let m = matches_of(&c.detail(d.tid).await, "group")[0].clone();
    assert_eq!(m["status"], "pending");
}

#[tokio::test]
async fn respects_starts_at() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let start = now() - 600;
    let iso = fmt_utc(start);
    let d = duel(&c, 2, 1, Some(&iso)).await;
    let before = game(&c, &d, 0, 1, (9, 9), start - 3600, 2).await;
    let after = game(&c, &d, 0, 1, (1, 0), start + 60, 2).await;
    link_once(&c.pool).await.unwrap();
    let fx = matches_of(&c.detail(d.tid).await, "group")[0].clone();
    assert_eq!(fx["status"], "played");
    assert_eq!(six_link(&c, id_of(&fx)).await, Some(after));
    assert_ne!(six_link(&c, id_of(&fx)).await, Some(before));

    // A tournament that has not started yet is not scanned at all.
    let future = fmt_utc(now() + 86_400);
    let f = duel(&c, 2, 1, Some(&future)).await;
    game(&c, &f, 0, 1, (1, 0), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    assert_eq!(
        matches_of(&c.detail(f.tid).await, "group")[0]["status"],
        "pending"
    );
}

#[tokio::test]
async fn second_run_is_a_no_op_and_played_matches_are_never_overwritten() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 1, None).await;
    game(&c, &d, 0, 1, (2, 0), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    assert_eq!(link_once(&c.pool).await.unwrap(), 0);

    let o = duel(&c, 2, 1, None).await;
    let fx = matches_of(&c.detail(o.tid).await, "group")[0].clone();
    assert_eq!(c.score(o.tid, id_of(&fx), 7, 7, None).await.status, 200);
    let six = game(&c, &o, 0, 1, (1, 0), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    let m = matches_of(&c.detail(o.tid).await, "group")[0].clone();
    assert_eq!(
        (m["homeScore"].clone(), m["source"].clone()),
        (7.into(), "manual".into())
    );
    assert_eq!(six_link(&c, id_of(&fx)).await, None);
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM evo_tournament_matches WHERE six_match_id = ?")
            .bind(six)
            .fetch_one(&c.pool)
            .await
            .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn two_legs_link_two_different_games_in_order() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let d = duel(&c, 2, 2, None).await;
    let t = now() + 2;
    let first = game(&c, &d, 0, 1, (1, 0), t, 2).await;
    let second = game(&c, &d, 1, 0, (2, 2), t + 1, 2).await;
    let third = game(&c, &d, 0, 1, (5, 0), t + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    let det = c.detail(d.tid).await;
    let fx = matches_of(&det, "group");
    assert_eq!(fx.len(), 2);
    let l1 = six_link(&c, id_of(&fx[0])).await;
    let l2 = six_link(&c, id_of(&fx[1])).await;
    let (r1, r2) = (
        fx[0]["round"].as_i64().unwrap(),
        fx[1]["round"].as_i64().unwrap(),
    );
    let (early, late) = if r1 < r2 { (l1, l2) } else { (l2, l1) };
    assert_eq!((early, late), (Some(first), Some(second)));
    assert_ne!(Some(third), l1);
    assert_ne!(Some(third), l2);
    assert_eq!(link_once(&c.pool).await.unwrap(), 0);
}

#[tokio::test]
async fn one_game_resolves_only_one_of_two_tournaments() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let a = duel(&c, 2, 1, None).await;
    // Same two players in a second tournament.
    let tid = c.create(1, 2, 1, None).await;
    c.set_entries(tid, &a.players).await;
    c.draw(tid, "seeded").await;
    game(&c, &a, 0, 1, (1, 0), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    let played = |d: &Value| matches_of(d, "group")[0]["status"] == "played";
    let (x, y) = (played(&c.detail(a.tid).await), played(&c.detail(tid).await));
    assert!(x ^ y, "exactly one tournament must consume the game");
}
