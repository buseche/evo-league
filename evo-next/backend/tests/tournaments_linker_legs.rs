//! Auto-linker with two-legged ties: leg 2 waits for leg 1 and never links a level aggregate.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use common::formats::leg_match;
use common::seed;
use common::sixgame::{game, now, six_link, Duel};
use common::tourney::ctx;
use common::unique_name;
use evo_next::tournaments::linker::link_once;
use serde_json::json;
use tokio::sync::Mutex;

static LOCK: Mutex<()> = Mutex::const_new(());

#[tokio::test]
async fn second_leg_waits_for_the_first_and_skips_a_level_aggregate() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let tid = c.ready_to_advance(4, 2, 1, json!({"finalLegs": 2})).await;
    let det = c.advance(tid).await.body["data"].clone();
    let (l1, l2) = (
        leg_match(&det, "knockout", 1, 1, 1),
        leg_match(&det, "knockout", 1, 1, 2),
    );
    let players: Vec<i32> = det["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["playerId"].as_i64().unwrap() as i32)
        .collect();
    let idx = |entry: &serde_json::Value| {
        let e = det["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == *entry)
            .unwrap();
        players
            .iter()
            .position(|p| e["playerId"].as_i64() == Some(i64::from(*p)))
            .unwrap()
    };
    let (hi, ai) = (idx(&l1["homeEntryId"]), idx(&l1["awayEntryId"]));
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

    // Leg 1 ends 1-1 (a draw is fine on a first leg); two more games are already waiting.
    let g1 = game(&c, &d, hi, ai, (1, 1), now() + 2, 2).await;
    let g2 = game(&c, &d, ai, hi, (1, 1), now() + 3, 2).await;
    let g3 = game(&c, &d, ai, hi, (2, 0), now() + 4, 2).await;

    assert!(link_once(&c.pool).await.unwrap() >= 1);
    assert_eq!(six_link(&c, l1["id"].as_i64().unwrap()).await, Some(g1));
    assert_eq!(six_link(&c, l2["id"].as_i64().unwrap()).await, None);

    // Leg 2 would make the aggregate 2-2: the level game g2 is skipped, decisive g3 links.
    assert!(link_once(&c.pool).await.unwrap() >= 1);
    assert_eq!(six_link(&c, l2["id"].as_i64().unwrap()).await, Some(g3));
    assert_ne!(six_link(&c, l2["id"].as_i64().unwrap()).await, Some(g2));
    let after = c.detail(tid).await;
    assert_eq!(leg_match(&after, "knockout", 1, 1, 2)["source"], "auto");
}
