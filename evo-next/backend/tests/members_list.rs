//! Member listing: status filters, search escaping, pagination and counts.

mod common;

use axum::http::StatusCode;
use common::access::{make, Persona};
use common::members::{get, insert_status, make_active, make_pending, names_in, now, reg};
use common::{build_state, unique_name};
use evo_next::routes::build_router;
use serde_json::{json, Value};

#[tokio::test]
async fn list_filters_by_derived_status_and_expired_ban_is_not_banned() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, admin) = make(&app, &pool, Persona::AdminRole).await;
    let tag = format!("f{}", unique_name().chars().skip(9).collect::<String>());
    let mk = |suffix: &str| format!("{tag}_{suffix}");

    let (active, _) = reg(&app, &pool, &mk("act")).await;
    let (pending, _) = reg(&app, &pool, &mk("pen")).await;
    let (rejected, _) = reg(&app, &pool, &mk("rej")).await;
    let (banned, _) = reg(&app, &pool, &mk("ban")).await;
    let (expired, _) = reg(&app, &pool, &mk("exp")).await;
    let (inactive_ban, _) = reg(&app, &pool, &mk("old")).await;
    let _ = active;
    sqlx::query("UPDATE weblm_players SET approved='no' WHERE player_id IN (?, ?, ?)")
        .bind(pending)
        .bind(rejected)
        .bind(banned)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE weblm_players SET rejected=1, rejectReason='bad data' WHERE player_id = ?")
        .bind(rejected)
        .execute(&pool)
        .await
        .unwrap();
    insert_status(&pool, banned, &mk("ban"), "B", "Y", 0, "perma").await;
    // Expired but not yet swept: must not count as banned.
    insert_status(&pool, expired, &mk("exp"), "B", "Y", now() - 10, "old").await;
    insert_status(&pool, inactive_ban, &mk("old"), "B", "N", 0, "lifted").await;

    let want = [
        ("pending", vec![mk("pen")]),
        ("rejected", vec![mk("rej")]),
        ("banned", vec![mk("ban")]),
        ("active", vec![mk("act"), mk("exp"), mk("old")]),
    ];
    for (status, expected) in want {
        let mut got = names_in(&app, &admin, &format!("status={status}&q={tag}")).await;
        got.sort();
        let mut exp = expected;
        exp.sort();
        assert_eq!(got, exp, "{status}");
    }
    assert_eq!(names_in(&app, &admin, &format!("q={tag}")).await.len(), 6);
    assert_eq!(
        names_in(&app, &admin, &format!("status=all&q={tag}"))
            .await
            .len(),
        6
    );

    let r = get(
        &app,
        &format!("/api/admin/members?status=banned&q={tag}"),
        &admin,
    )
    .await;
    let item = &r.body["data"]["items"][0];
    assert_eq!(item["status"], "banned");
    assert_eq!(item["activeBan"]["reason"], "perma");
    assert_eq!(item["activeBan"]["expiresAt"], Value::Null);
    assert_eq!(item["activeBan"]["forumLink"], Value::Null);
    let r = get(
        &app,
        &format!("/api/admin/members?status=rejected&q={tag}"),
        &admin,
    )
    .await;
    assert_eq!(r.body["data"]["items"][0]["rejectReason"], "bad data");
    let r = get(
        &app,
        &format!("/api/admin/members?status=active&q={tag}_exp"),
        &admin,
    )
    .await;
    let item = &r.body["data"]["items"][0];
    assert_eq!(item["activeBan"], Value::Null);
    assert_eq!(item["rejectReason"], Value::Null);
    assert_eq!(item["mail"], Value::Null, "registration stores n/a");
    assert!(item["joinDate"].as_str().unwrap().ends_with('Z'));
}

#[tokio::test]
async fn search_escapes_wildcards() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, admin) = make(&app, &pool, Persona::AdminRole).await;
    let tag = format!("w{}", unique_name().chars().skip(10).collect::<String>());
    for n in [format!("{tag}_a"), format!("{tag}Xa"), format!("{tag}-b")] {
        reg(&app, &pool, &n).await;
    }
    // The API refuses '%' in names, but legacy rows may contain it.
    sqlx::query("UPDATE weblm_players SET name = ? WHERE name = ?")
        .bind(format!("{tag}%b"))
        .bind(format!("{tag}-b"))
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        names_in(&app, &admin, &format!("q={tag}_a")).await,
        vec![format!("{tag}_a")]
    );
    assert_eq!(
        names_in(&app, &admin, &format!("q={tag}%25b")).await,
        vec![format!("{tag}%b")]
    );
    assert_eq!(
        names_in(&app, &admin, &format!("q={tag}%25")).await.len(),
        1
    );
    assert_eq!(names_in(&app, &admin, &format!("q={tag}")).await.len(), 3);
    assert!(names_in(&app, &admin, "q=zzzz-no-such-member")
        .await
        .is_empty());
    // Other suites assert that no player name contains a literal '%'.
    sqlx::query("UPDATE weblm_players SET name = ? WHERE name = ?")
        .bind(format!("{tag}-b"))
        .bind(format!("{tag}%b"))
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn pagination_has_no_gaps_and_roles_are_batched() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, admin) = make(&app, &pool, Persona::AdminRole).await;
    let tag = format!("p{}", unique_name().chars().skip(10).collect::<String>());
    let mut ids = Vec::new();
    for i in 0..7 {
        let (id, _) = reg(&app, &pool, &format!("{tag}_{i}")).await;
        ids.push(id);
    }
    common::access::grant_role(&pool, ids[1], "moderator").await;
    common::access::set_legacy(&pool, ids[2], "yes", "no", "no").await;
    let mut seen = Vec::new();
    let mut cursor: Option<i64> = None;
    let mut roles = std::collections::HashMap::new();
    loop {
        let c = cursor.map(|c| format!("&cursor={c}")).unwrap_or_default();
        let r = get(
            &app,
            &format!("/api/admin/members?q={tag}&limit=3{c}"),
            &admin,
        )
        .await;
        for i in r.body["data"]["items"].as_array().unwrap() {
            seen.push(i["id"].as_i64().unwrap());
            roles.insert(i["id"].as_i64().unwrap(), i["roles"].clone());
        }
        match r.body["data"]["nextCursor"].as_i64() {
            Some(n) => cursor = Some(n),
            None => break,
        }
    }
    let mut expected: Vec<i64> = ids.iter().map(|i| *i as i64).collect();
    expected.sort_by(|a, b| b.cmp(a));
    assert_eq!(seen, expected);
    assert_eq!(roles[&(ids[1] as i64)], json!(["moderator"]));
    assert_eq!(roles[&(ids[2] as i64)], json!(["admin"]));
    assert_eq!(roles[&(ids[0] as i64)], json!([]));
}

#[tokio::test]
async fn counts_equal_list_totals() {
    let Some((pool, state)) = build_state(true, false).await else {
        return;
    };
    let app = build_router(state);
    let (_, admin) = make(&app, &pool, Persona::AdminRole).await;
    let (b, bn, _) = make_active(&app, &pool).await;
    insert_status(&pool, b, &bn, "B", "Y", 0, "x").await;
    insert_status(&pool, b, &bn, "B", "Y", now() - 5, "expired twin").await;
    make_pending(&app, &pool).await;
    let first = get(&app, "/api/admin/members/counts", &admin).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body["data"].as_object().unwrap().len(), 4);
    let mut total = 0;
    for status in ["pending", "active", "banned", "rejected"] {
        let mut n = 0;
        let mut cursor: Option<i64> = None;
        loop {
            let c = cursor.map(|c| format!("&cursor={c}")).unwrap_or_default();
            let r = get(
                &app,
                &format!("/api/admin/members?status={status}&limit=50{c}"),
                &admin,
            )
            .await;
            n += r.body["data"]["items"].as_array().unwrap().len() as i64;
            match r.body["data"]["nextCursor"].as_i64() {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }
        let counts = get(&app, "/api/admin/members/counts", &admin).await;
        assert_eq!(counts.body["data"][status].as_i64().unwrap(), n, "{status}");
        total += n;
    }
    let (all,): (i64,) = sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_players")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, all);
}
