//! Pure knockout format (groupStage = false): no phase 1, the draw builds the bracket.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::formats::{count_stage, leg_match, mid, status_of};
use common::seed;
use common::sixgame::{game, now, Duel};
use common::tourney::{ctx, matches_of, Ctx};
use common::unique_name;
use evo_next::tournaments::linker::link_once;
use serde_json::{json, Value};
use tokio::sync::Mutex;

static LOCK: Mutex<()> = Mutex::const_new(());

async fn create_ko(c: &Ctx, extra: Value) -> common::Reply {
    let mut body = json!({"name": "Cup", "groupStage": false});
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    c.admin_req("POST", "/api/admin/tournaments", Some(body))
        .await
}

/// Creates a pure knockout, enters `n` players and draws it; returns the detail.
async fn drawn_ko(c: &Ctx, n: usize, extra: Value, mode: &str) -> (i64, Vec<i32>, Value) {
    let r = create_ko(c, extra).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let tid = r.body["data"]["id"].as_i64().unwrap();
    let ids = c.new_players(n).await;
    assert_eq!(c.set_entries(tid, &ids).await.status, StatusCode::OK);
    let r = c.draw(tid, mode).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    (tid, ids, r.body["data"].clone())
}

/// Entry id of the entry holding `seed` (1-based).
fn entry_of_seed(d: &Value, seed: i64) -> Value {
    d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["seed"] == seed)
        .unwrap_or_else(|| panic!("no entry with seed {seed}"))["id"]
        .clone()
}

/// Plays every ready pending knockout or third-place match until none is left. The tie's first
/// entry wins every leg (leg 2 has the sides flipped), so aggregates are never level.
async fn play_out(c: &Ctx, tid: i64) -> Value {
    loop {
        let d = c.detail(tid).await;
        let ready = d["matches"].as_array().unwrap().iter().find(|m| {
            m["status"] == "pending"
                && !m["homeEntryId"].is_null()
                && !m["awayEntryId"].is_null()
                && (m["leg"] == 1 || m["stage"] == "third_place" || prior_leg_played(&d, m))
        });
        let Some(m) = ready else { return d };
        let (h, a) = if m["leg"] == 2 { (0, 1) } else { (1, 0) };
        c.score_ok(tid, mid(m), h, a, None).await;
    }
}

fn prior_leg_played(d: &Value, m: &Value) -> bool {
    d["matches"].as_array().unwrap().iter().any(|x| {
        x["stage"] == m["stage"]
            && x["round"] == m["round"]
            && x["slot"] == m["slot"]
            && x["leg"] == 1
            && x["status"] == "played"
    })
}

#[tokio::test]
async fn create_exposes_the_flag_with_neutral_phase_one_values() {
    let Some(c) = ctx().await else { return };
    let r = create_ko(&c, json!({"knockoutLegs": 2, "numGroups": 5})).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let t = &r.body["data"];
    assert_eq!(t["groupStage"], false);
    assert_eq!(t["finalFormat"], "knockout");
    assert_eq!(t["knockoutLegs"], 2);
    assert_eq!(
        (
            t["numGroups"].clone(),
            t["qualifiersPerGroup"].clone(),
            t["groupLegs"].clone()
        ),
        (1.into(), 1.into(), 1.into())
    );
}

#[tokio::test]
async fn single_leg_four_players_go_straight_to_the_bracket() {
    let Some(c) = ctx().await else { return };
    let (tid, _, d) = drawn_ko(&c, 4, json!({}), "seeded").await;
    assert_eq!(status_of(&d), "knockout");
    assert_eq!(d["tournament"]["groupStage"], false);
    assert_eq!(count_stage(&d, "group"), 0);
    assert_eq!(count_stage(&d, "knockout"), 3);
    assert!(d["standings"].as_object().unwrap().is_empty());
    assert!(d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["groupLabel"].is_null()));
    let first = leg_match(&d, "knockout", 1, 1, 1);
    assert_eq!(first["homeEntryId"], entry_of_seed(&d, 1));
    assert_eq!(first["awayEntryId"], entry_of_seed(&d, 4));
    let second = leg_match(&d, "knockout", 1, 2, 1);
    assert_eq!(second["homeEntryId"], entry_of_seed(&d, 2));
    assert_eq!(second["awayEntryId"], entry_of_seed(&d, 3));

    let d = play_out(&c, tid).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["champion"], entry_of_seed(&d, 1));
    assert_eq!(d["podium"]["second"], entry_of_seed(&d, 2));
    assert!(d["podium"]["third"].is_null());
}

#[tokio::test]
async fn six_players_give_the_two_best_seeds_a_bye() {
    let Some(c) = ctx().await else { return };
    let (tid, _, d) = drawn_ko(&c, 6, json!({}), "seeded").await;
    assert_eq!(count_stage(&d, "knockout"), 7);
    let byes: Vec<Value> = matches_of(&d, "knockout")
        .into_iter()
        .filter(|m| m["round"] == 1 && m["status"] == "played")
        .collect();
    assert_eq!(byes.len(), 2);
    let mut winners: Vec<Value> = byes.iter().map(|m| m["winnerEntryId"].clone()).collect();
    winners.sort_by_key(|w| w.as_i64());
    let mut top: Vec<Value> = vec![entry_of_seed(&d, 1), entry_of_seed(&d, 2)];
    top.sort_by_key(|w| w.as_i64());
    assert_eq!(winners, top);
    let d = play_out(&c, tid).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["champion"], entry_of_seed(&d, 1));
}

#[tokio::test]
async fn five_players_three_byes_and_round_two_is_prefilled() {
    let Some(c) = ctx().await else { return };
    let (tid, _, d) = drawn_ko(&c, 5, json!({}), "seeded").await;
    let r1 = matches_of(&d, "knockout")
        .into_iter()
        .filter(|m| m["round"] == 1)
        .collect::<Vec<_>>();
    assert_eq!(r1.len(), 4);
    assert_eq!(r1.iter().filter(|m| m["status"] == "played").count(), 3);
    let pending = r1.iter().find(|m| m["status"] == "pending").unwrap();
    assert_eq!(pending["homeEntryId"], entry_of_seed(&d, 4));
    assert_eq!(pending["awayEntryId"], entry_of_seed(&d, 5));
    let semi = leg_match(&d, "knockout", 2, 1, 1);
    assert_eq!(semi["homeEntryId"], entry_of_seed(&d, 1));
    assert!(semi["awayEntryId"].is_null());
    let d = play_out(&c, tid).await;
    assert_eq!(status_of(&d), "finished");
}

#[tokio::test]
async fn odd_counts_two_three_seven_and_nine_finish() {
    let Some(c) = ctx().await else { return };
    for n in [2, 3, 7, 9] {
        let (tid, _, d) = drawn_ko(&c, n, json!({}), "seeded").await;
        assert_eq!(status_of(&d), "knockout", "n={n}");
        let d = play_out(&c, tid).await;
        assert_eq!(status_of(&d), "finished", "n={n}");
        assert_eq!(d["champion"], entry_of_seed(&d, 1), "n={n}");
    }
}

#[tokio::test]
async fn two_legged_ties_with_third_place_and_two_legged_final() {
    let Some(c) = ctx().await else { return };
    let extra = json!({"knockoutLegs": 2, "finalLegs": 2, "thirdPlace": true});
    let (tid, _, d) = drawn_ko(&c, 4, extra, "seeded").await;
    assert_eq!(count_stage(&d, "knockout"), 6);
    assert_eq!(count_stage(&d, "third_place"), 1);
    let l1 = leg_match(&d, "knockout", 1, 1, 1);
    let l2 = leg_match(&d, "knockout", 1, 1, 2);
    assert_eq!(l1["homeEntryId"], l2["awayEntryId"]);
    let d = play_out(&c, tid).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["podium"]["first"], entry_of_seed(&d, 1));
    assert_eq!(d["podium"]["second"], entry_of_seed(&d, 2));
    // The single-leg third-place match is won by its home side, the first semi-final loser.
    assert_eq!(d["podium"]["third"], entry_of_seed(&d, 4));
}

#[tokio::test]
async fn only_the_final_is_two_legged_when_final_legs_is_two() {
    let Some(c) = ctx().await else { return };
    let (tid, _, d) = drawn_ko(&c, 4, json!({"finalLegs": 2}), "seeded").await;
    assert_eq!(count_stage(&d, "knockout"), 4);
    assert_eq!(leg_match(&d, "knockout", 2, 1, 2)["leg"], 2);
    let d = play_out(&c, tid).await;
    assert_eq!(status_of(&d), "finished");
}

#[tokio::test]
async fn level_aggregate_needs_penalties() {
    let Some(c) = ctx().await else { return };
    let (tid, _, d) = drawn_ko(&c, 2, json!({"finalLegs": 2}), "seeded").await;
    let l1 = leg_match(&d, "knockout", 1, 1, 1);
    let l2 = leg_match(&d, "knockout", 1, 1, 2);
    c.score_ok(tid, mid(&l1), 1, 1, None).await;
    let r = c.score(tid, mid(&l2), 0, 0, None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let d = c.score_ok(tid, mid(&l2), 0, 0, Some("away")).await;
    assert_eq!(status_of(&d), "finished");
    assert_eq!(d["champion"], l1["homeEntryId"]);
}

#[tokio::test]
async fn random_draw_assigns_a_permutation_of_seeds() {
    let Some(c) = ctx().await else { return };
    let (_, _, d) = drawn_ko(&c, 8, json!({}), "random").await;
    let mut seeds: Vec<i64> = d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["seed"].as_i64().unwrap())
        .collect();
    seeds.sort();
    assert_eq!(seeds, (1..=8).collect::<Vec<_>>());
    assert_eq!(count_stage(&d, "knockout"), 7);
}

#[tokio::test]
async fn draw_validation_failures_keep_the_tournament_in_draft() {
    let Some(c) = ctx().await else { return };
    for (n, extra) in [
        (3, json!({"thirdPlace": true})),
        (1, json!({})),
        (0, json!({})),
    ] {
        let r = create_ko(&c, extra).await;
        let tid = r.body["data"]["id"].as_i64().unwrap();
        let ids = c.new_players(n).await;
        c.set_entries(tid, &ids).await;
        let r = c.draw(tid, "seeded").await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "n={n}");
        assert_eq!(status_of(&c.detail(tid).await), "draft");
    }
}

#[tokio::test]
async fn contradictory_create_payloads_are_rejected() {
    let Some(c) = ctx().await else { return };
    for extra in [
        json!({"finalFormat": "league"}),
        json!({"finalFormat": "none"}),
        json!({"knockoutLegs": 3}),
        json!({"finalLeagueLegs": 2}),
    ] {
        let r = create_ko(&c, extra.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{extra}");
    }
}

#[tokio::test]
async fn advance_is_a_conflict_without_a_group_stage() {
    let Some(c) = ctx().await else { return };
    let (tid, _, _) = drawn_ko(&c, 4, json!({}), "seeded").await;
    assert_eq!(c.advance(tid).await.status, StatusCode::CONFLICT);
    assert_eq!(c.knockout(tid).await.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn corrections_after_finish_follow_the_bracket_rules() {
    let Some(c) = ctx().await else { return };
    let (tid, _, _) = drawn_ko(&c, 4, json!({}), "seeded").await;
    let d = play_out(&c, tid).await;
    let fin = leg_match(&d, "knockout", 2, 1, 1);
    let d = c.score_ok(tid, mid(&fin), 0, 2, None).await;
    assert_eq!(d["champion"], fin["awayEntryId"]);
    assert_eq!(status_of(&d), "finished");
    let semi = leg_match(&d, "knockout", 1, 1, 1);
    let r = c.score(tid, mid(&semi), 0, 5, None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn legacy_payload_keeps_the_group_stage() {
    let Some(c) = ctx().await else { return };
    let (tid, _) = c.drawn(4, 2, 2, 1).await;
    let d = c.detail(tid).await;
    assert_eq!(d["tournament"]["groupStage"], true);
    assert_eq!(status_of(&d), "groups");
    assert_eq!(count_stage(&d, "group"), 2);
    assert_eq!(d["standings"].as_object().unwrap().len(), 2);
    let r = c
        .admin_req(
            "POST",
            "/api/admin/tournaments",
            Some(json!({"name": "x", "numGroups": 2, "qualifiersPerGroup": 2})),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn linker_links_the_first_round_games() {
    let Some(c) = ctx().await else { return };
    let _g = LOCK.lock().await;
    let (tid, players, d) = drawn_ko(&c, 4, json!({}), "seeded").await;
    let mut profiles = Vec::new();
    for p in &players {
        let name = format!("{}{}", &unique_name()[..12], p % 1000);
        profiles.push(seed::profile(&c.pool, *p, &name, 0, 0).await);
    }
    let duel = Duel {
        tid,
        players: players.clone(),
        profiles,
    };
    let first = leg_match(&d, "knockout", 1, 1, 1);
    let idx = |entry: &Value| {
        let e = d["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == *entry)
            .unwrap();
        players.iter().position(|p| e["playerId"] == *p).unwrap()
    };
    let (hi, ai) = (idx(&first["homeEntryId"]), idx(&first["awayEntryId"]));
    game(&c, &duel, hi, ai, (2, 0), now() + 2, 2).await;
    assert!(link_once(&c.pool).await.unwrap() >= 1);
    let after = c.detail(tid).await;
    let m = leg_match(&after, "knockout", 1, 1, 1);
    assert_eq!(m["source"], "auto");
    assert_eq!(m["winnerEntryId"], first["homeEntryId"]);
    let fin = leg_match(&after, "knockout", 2, 1, 1);
    assert_eq!(fin["homeEntryId"], first["homeEntryId"]);
}
