//! Ban-expiry task: legacy runDaily semantics plus the rejected-member and audit additions.

mod common;

use common::members::*;
use common::{build_state, unique_name};
use evo_next::members::expiry::{expire_once, ExpiryReport};
use sqlx::MySqlPool;

async fn player(app: &axum::Router, pool: &MySqlPool, approved: &str) -> (i32, String) {
    let name = unique_name();
    let (id, _) = common::register_player(app, pool, &name).await;
    sqlx::query("UPDATE weblm_players SET approved = ? WHERE player_id = ?")
        .bind(approved)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    (id, name)
}

#[tokio::test]
async fn sweep_restores_only_when_no_other_active_ban_and_not_rejected() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = evo_next::routes::build_router(state);
    let past = now() - 60;
    let future = now() + 86_400;

    let (warned, wn) = player(&app, &pool, "yes").await;
    insert_status(&pool, warned, &wn, "W", "Y", past, "w").await;

    let (lone, ln) = player(&app, &pool, "no").await;
    insert_status(&pool, lone, &ln, "B", "Y", past, "lone").await;
    let lone_hash = hash6_of(&pool, lone).await;
    assert_eq!(sixserver_login(&pool, &lone_hash).await, None);

    let (stacked, sn) = player(&app, &pool, "no").await;
    insert_status(&pool, stacked, &sn, "B", "Y", past, "old").await;
    let live = insert_status(&pool, stacked, &sn, "B", "Y", future, "live").await;

    let (rejected, rn) = player(&app, &pool, "no").await;
    sqlx::query("UPDATE weblm_players SET rejected = 1 WHERE player_id = ?")
        .bind(rejected)
        .execute(&pool)
        .await
        .unwrap();
    insert_status(&pool, rejected, &rn, "B", "Y", past, "rej").await;

    let (permanent, pn) = player(&app, &pool, "no").await;
    insert_status(&pool, permanent, &pn, "B", "Y", 0, "forever").await;

    let (twice, tn) = player(&app, &pool, "no").await;
    insert_status(&pool, twice, &tn, "B", "Y", past, "a").await;
    insert_status(&pool, twice, &tn, "B", "Y", past - 5, "b").await;

    let report = expire_once(&pool).await.unwrap();
    assert!(report.warnings_expired >= 1 && report.bans_expired >= 5);
    assert!(report.players_restored >= 2);

    assert_eq!(status_rows(&pool, warned, "W", "N").await, 1);
    assert_eq!(player_state(&pool, warned).await.0, "yes");

    assert_eq!(player_state(&pool, lone).await.0, "yes");
    assert_eq!(status_rows(&pool, lone, "B", "N").await, 1);
    assert_eq!(sixserver_login(&pool, &lone_hash).await, Some(lone));
    let audit = audit_for(&pool, "member.ban_expired", lone).await;
    assert_eq!(audit, vec![(None, None)]);

    assert_eq!(player_state(&pool, stacked).await.0, "no");
    assert_eq!(status_rows(&pool, stacked, "B", "N").await, 1);
    let (active,): (String,) =
        sqlx::query_as("SELECT `active` FROM weblm_playerstatus WHERE id = ?")
            .bind(live)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(active, "Y");
    assert!(audit_for(&pool, "member.ban_expired", stacked)
        .await
        .is_empty());

    assert_eq!(player_state(&pool, rejected).await.0, "no");
    assert_eq!(status_rows(&pool, rejected, "B", "N").await, 1);
    assert!(audit_for(&pool, "member.ban_expired", rejected)
        .await
        .is_empty());

    assert_eq!(player_state(&pool, permanent).await.0, "no");
    assert_eq!(status_rows(&pool, permanent, "B", "Y").await, 1);

    assert_eq!(player_state(&pool, twice).await.0, "yes");
    assert_eq!(status_rows(&pool, twice, "B", "N").await, 2);
    assert_eq!(audit_for(&pool, "member.ban_expired", twice).await.len(), 1);
}

#[tokio::test]
async fn second_sweep_is_a_no_op() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = evo_next::routes::build_router(state);
    let (id, name) = player(&app, &pool, "no").await;
    insert_status(&pool, id, &name, "B", "Y", now() - 10, "x").await;
    expire_once(&pool).await.unwrap();
    let audits = audit_for(&pool, "member.ban_expired", id).await.len();
    assert_eq!(audits, 1);
    assert_eq!(expire_once(&pool).await.unwrap(), ExpiryReport::default());
    assert_eq!(
        audit_for(&pool, "member.ban_expired", id).await.len(),
        audits
    );
    assert_eq!(player_state(&pool, id).await.0, "yes");
}

#[tokio::test]
async fn stale_row_of_an_already_active_member_is_closed_silently() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = evo_next::routes::build_router(state);
    // An already-restored player (approved yes) with a stale active row: no audit, no change.
    let (id, name) = player(&app, &pool, "yes").await;
    insert_status(&pool, id, &name, "B", "Y", now() - 10, "stale").await;
    expire_once(&pool).await.unwrap();
    assert_eq!(status_rows(&pool, id, "B", "N").await, 1);
    assert!(audit_for(&pool, "member.ban_expired", id).await.is_empty());
}
