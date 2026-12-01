//! Auto-linker on knockout fixtures: drawn games stay pending, decisive ones advance the bracket.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use common::seed;
use common::sixgame::{game, now, Duel};
use common::tourney::{ctx, knockout_match};
use common::unique_name;
use evo_next::tournaments::linker::link_once;
use serde_json::Value;
use tokio::sync::Mutex;

static LOCK: Mutex<()> = Mutex::const_new(());

#[tokio::test]
async fn drawn_knockout_stays_pending_and_decisive_game_finishes_the_tournament() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let tid = c.create(2, 1, 1, None).await;
    let players = c.new_players(4).await;
    c.set_entries(tid, &players).await;
    c.draw(tid, "seeded").await;
    c.play_all_groups(tid).await;
    let det = c.knockout(tid).await.body["data"].clone();
    let fin = knockout_match(&det, 1, 1);
    let player_of = |entry: &Value| {
        let e = det["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == *entry)
            .unwrap();
        players.iter().position(|p| e["playerId"] == *p).unwrap()
    };
    let (hi, ai) = (
        player_of(&fin["homeEntryId"]),
        player_of(&fin["awayEntryId"]),
    );
    let mut profiles = Vec::new();
    for p in &players {
        let name = format!("{}{}", &unique_name()[..12], p % 1000);
        profiles.push(seed::profile(&c.pool, *p, &name, 0, 0).await);
    }
    let d = Duel {
        tid,
        players: players.clone(),
        profiles,
    };

    game(&c, &d, hi, ai, (2, 2), now() + 2, 2).await;
    link_once(&c.pool).await.unwrap();
    assert_eq!(
        knockout_match(&c.detail(tid).await, 1, 1)["status"],
        "pending"
    );

    // Decisive game with the away entry's player on the Sixserver home side.
    game(&c, &d, ai, hi, (3, 0), now() + 3, 2).await;
    assert!(link_once(&c.pool).await.unwrap() >= 1);
    let after = c.detail(tid).await;
    let f = knockout_match(&after, 1, 1);
    assert_eq!(
        (f["homeScore"].clone(), f["awayScore"].clone()),
        (0.into(), 3.into())
    );
    assert_eq!(f["source"], "auto");
    assert_eq!(f["winnerEntryId"], fin["awayEntryId"]);
    assert_eq!(after["tournament"]["status"], "finished");
    assert_eq!(after["champion"], fin["awayEntryId"]);
}
