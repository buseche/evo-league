//! Admin API of /api/admin: guard, creation, player search, entries, delete, draw.
//! Gated by TEST_DATABASE_URL (see common).

mod common;

use axum::http::StatusCode;
use common::tourney::ctx;
use common::{send, unique_name};
use serde_json::json;

#[tokio::test]
async fn admin_routes_require_login_and_admin_role() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let routes: Vec<(&str, String, Option<serde_json::Value>)> = vec![
        ("GET", "/api/admin/players?q=a".into(), None),
        (
            "POST",
            "/api/admin/tournaments".into(),
            Some(json!({"name": "x", "numGroups": 2, "qualifiersPerGroup": 2, "groupLegs": 1})),
        ),
        ("DELETE", format!("/api/admin/tournaments/{tid}"), None),
        (
            "PUT",
            format!("/api/admin/tournaments/{tid}/entries"),
            Some(json!({"playerIds": []})),
        ),
        (
            "POST",
            format!("/api/admin/tournaments/{tid}/draw"),
            Some(json!({"mode": "random"})),
        ),
        (
            "PUT",
            format!("/api/admin/tournaments/{tid}/matches/1"),
            Some(json!({"homeScore": 1, "awayScore": 0})),
        ),
        (
            "POST",
            format!("/api/admin/tournaments/{tid}/knockout"),
            None,
        ),
    ];
    for (method, uri, body) in routes {
        let anon = send(&c.app, method, &uri, body.clone(), None).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let user = c.user_req(method, &uri, body).await;
        assert_eq!(user.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
    // The forbidden attempts must not have touched the tournament.
    assert_eq!(c.detail(tid).await["tournament"]["status"], "draft");
}

#[tokio::test]
async fn create_returns_shape_and_normalizes_start_time() {
    let Some(c) = ctx().await else { return };
    let body = json!({"name": "  Liga  ", "numGroups": 2, "qualifiersPerGroup": 2, "groupLegs": 2,
                      "startsAt": "2026-12-01T12:00:00+02:00"});
    let r = c
        .admin_req("POST", "/api/admin/tournaments", Some(body))
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let d = &r.body["data"];
    assert_eq!(r.body["ok"], true);
    assert_eq!(d["name"], "Liga");
    assert_eq!(d["status"], "draft");
    assert_eq!(d["groupLegs"], 2);
    assert_eq!(d["entryCount"], 0);
    assert_eq!(d["startsAt"], "2026-12-01T10:00:00Z");
    let none = c.create(2, 2, 1, None).await;
    assert!(c.detail(none).await["tournament"]["startsAt"].is_null());
}

#[tokio::test]
async fn create_rejects_invalid_input_with_422() {
    let Some(c) = ctx().await else { return };
    let ok = json!({"name": "Cup", "numGroups": 2, "qualifiersPerGroup": 2, "groupLegs": 1});
    let patches = [
        json!({"name": ""}),
        json!({"name": "x".repeat(101)}),
        json!({"numGroups": 0}),
        json!({"numGroups": 9}),
        json!({"qualifiersPerGroup": 0}),
        json!({"qualifiersPerGroup": 5}),
        json!({"groupLegs": 3}),
        json!({"numGroups": 1, "qualifiersPerGroup": 1}),
        json!({"startsAt": "not a date"}),
    ];
    for patch in patches {
        let mut body = ok.clone();
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let r = c
            .admin_req("POST", "/api/admin/tournaments", Some(body.clone()))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(r.body["status"], 422);
    }
    let missing = c
        .admin_req("POST", "/api/admin/tournaments", Some(json!({"name": "x"})))
        .await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn player_search_filters_escapes_and_caps() {
    let Some(c) = ctx().await else { return };
    let tag = format!("q{}", unique_name());
    let tag = &tag[..12];
    for i in 0..22 {
        common::seed::approved_player(&c.pool, &format!("{tag}{i:02}")).await;
    }
    common::seed::insert_player(&c.pool, &format!("{tag}zz"), "no").await;
    common::seed::approved_player(&c.pool, &format!("{tag}%wild")).await;

    let r = c
        .admin_req("GET", &format!("/api/admin/players?q={tag}"), None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let items = r.body["data"].as_array().unwrap();
    assert_eq!(items.len(), 20);
    let names: Vec<&str> = items.iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert!(
        !names.iter().any(|n| n.ends_with("zz")),
        "unapproved leaked"
    );
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);

    // A literal % must match only the name that contains one.
    let r = c
        .admin_req("GET", &format!("/api/admin/players?q={tag}%25"), None)
        .await;
    let items = r.body["data"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert!(items[0]["name"].as_str().unwrap().contains('%'));

    for uri in [
        "/api/admin/players",
        "/api/admin/players?q=",
        "/api/admin/players?q=%20",
    ] {
        let r = c.admin_req("GET", uri, None).await;
        assert_eq!(r.body["data"], json!([]), "{uri}");
    }
}

#[tokio::test]
async fn entries_replace_keep_order_and_validate() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let ids = c.new_players(5).await;
    let unapproved =
        common::seed::insert_player(&c.pool, &format!("u{}", &unique_name()[..10]), "no").await;

    let r = c.set_entries(tid, &[ids[2], ids[0], ids[1]]).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    let entries = d["entries"].as_array().unwrap();
    let order: Vec<i64> = entries
        .iter()
        .map(|e| e["playerId"].as_i64().unwrap())
        .collect();
    assert_eq!(order, vec![ids[2] as i64, ids[0] as i64, ids[1] as i64]);
    let seeds: Vec<i64> = entries
        .iter()
        .map(|e| e["seed"].as_i64().unwrap())
        .collect();
    assert_eq!(seeds, vec![1, 2, 3]);
    assert!(entries[0]["playerName"].is_string() && entries[0]["groupLabel"].is_null());
    assert_eq!(d["tournament"]["entryCount"], 3);
    assert_eq!(d["matches"], json!([]));
    assert_eq!(d["standings"], json!({}));
    assert!(d["champion"].is_null());

    for bad in [
        vec![unapproved],
        vec![ids[0], 2_000_000_000],
        vec![ids[0], ids[0]],
        vec![0],
    ] {
        let r = c.set_entries(tid, &bad).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
    }
    // Rejected updates leave the previous list intact; a replace swaps it wholesale.
    assert_eq!(c.detail(tid).await["entries"].as_array().unwrap().len(), 3);
    let r = c.set_entries(tid, &[ids[4]]).await;
    assert_eq!(r.body["data"]["entries"].as_array().unwrap().len(), 1);
    let r = c.set_entries(tid, &[]).await;
    assert_eq!(r.status, StatusCode::OK);

    let missing = c.set_entries(999_999_999, &[ids[0]]).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_only_while_draft() {
    let Some(c) = ctx().await else { return };
    let tid = c.create(2, 2, 1, None).await;
    let r = c
        .admin_req("DELETE", &format!("/api/admin/tournaments/{tid}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c.user_req("GET", &format!("/api/tournaments/{tid}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let again = c
        .admin_req("DELETE", &format!("/api/admin/tournaments/{tid}"), None)
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);

    let (drawn, _) = c.drawn(4, 2, 1, 1).await;
    let r = c
        .admin_req("DELETE", &format!("/api/admin/tournaments/{drawn}"), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(c.detail(drawn).await["tournament"]["status"], "groups");
}
