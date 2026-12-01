//! Keyset pagination over /api/me/matches. Gated by TEST_DATABASE_URL (see common).

mod common;

use common::seed::{self, MatchSeed};
use common::{build_state, register_player, send, unique_name};
use evo_next::routes::build_router;

#[tokio::test]
async fn walks_all_pages_without_gaps_or_duplicates() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let n = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &n).await;
    let (xuid, _) = register_player(&app, &pool, &unique_name()).await;
    let me = seed::profile(&pool, uid, &format!("{n}me"), 0, 0).await;
    let foe = seed::profile(&pool, xuid, &format!("{n}foe"), 0, 0).await;

    let mut mine = Vec::new();
    for i in 0..45 {
        let m = seed::insert_match(&pool, &MatchSeed::default()).await;
        seed::played(&pool, m, me, i % 2 == 0, (0, 0)).await;
        seed::played(&pool, m, foe, i % 2 != 0, (0, 0)).await;
        mine.push(m);
        // Interleaved foreign match so ids of the user's matches are not contiguous.
        let o = seed::insert_match(&pool, &MatchSeed::default()).await;
        seed::played(&pool, o, foe, true, (0, 0)).await;
    }
    mine.reverse();

    let mut seen = Vec::new();
    let mut cursor: Option<i64> = None;
    let mut pages = 0;
    loop {
        let q = cursor.map_or(String::new(), |c| format!("&cursor={c}"));
        let r = send(
            &app,
            "GET",
            &format!("/api/me/matches?limit=20{q}"),
            None,
            Some(&cookie),
        )
        .await;
        assert_eq!(r.status, 200);
        let items = r.body["data"]["items"].as_array().unwrap();
        seen.extend(items.iter().map(|i| i["id"].as_i64().unwrap()));
        pages += 1;
        match r.body["data"]["nextCursor"].as_i64() {
            Some(c) => {
                assert_eq!(items.len(), 20);
                assert_eq!(c, items.last().unwrap()["id"].as_i64().unwrap());
                cursor = Some(c);
            }
            None => break,
        }
    }
    assert_eq!(pages, 3);
    assert_eq!(seen, mine);
}

#[tokio::test]
async fn default_limit_is_20_and_exact_fit_has_no_cursor() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let n = unique_name();
    let (uid, cookie) = register_player(&app, &pool, &n).await;
    let me = seed::profile(&pool, uid, &format!("{n}me"), 0, 0).await;
    for _ in 0..21 {
        let m = seed::insert_match(&pool, &MatchSeed::default()).await;
        seed::played(&pool, m, me, true, (0, 0)).await;
    }
    let r = send(&app, "GET", "/api/me/matches", None, Some(&cookie)).await;
    assert_eq!(r.body["data"]["items"].as_array().unwrap().len(), 20);
    assert!(r.body["data"]["nextCursor"].is_i64());

    let r = send(&app, "GET", "/api/me/matches?limit=21", None, Some(&cookie)).await;
    assert_eq!(r.body["data"]["items"].as_array().unwrap().len(), 21);
    assert!(r.body["data"]["nextCursor"].is_null());
}
