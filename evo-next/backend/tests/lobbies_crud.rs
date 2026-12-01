//! Guards, validation and CRUD of /api/admin/lobbies (gated by TEST_DATABASE_URL).

mod common;

use axum::http::{header, StatusCode};
use common::lobbies::names;
use common::send;
use common::tourney::ctx;
use serde_json::json;

#[tokio::test]
async fn lobby_routes_require_login_and_admin_role() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let routes = [
        ("GET", "/api/admin/lobbies"),
        ("POST", "/api/admin/lobbies"),
        ("PUT", "/api/admin/lobbies/1"),
        ("DELETE", "/api/admin/lobbies/1"),
        ("PUT", "/api/admin/lobbies/order"),
        ("POST", "/api/admin/lobbies/import-running"),
        ("POST", "/api/admin/server/restart"),
    ];
    for (method, uri) in routes {
        let anon = send(&c.app, method, uri, Some(json!({})), None).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        // An invalid body must not mask the 403.
        let user = send(&c.app, method, uri, Some(json!({})), Some(&c.user)).await;
        assert_eq!(user.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
}

#[tokio::test]
async fn non_numeric_and_missing_ids_are_404_problem_json() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let body = json!({"name": "x", "type": "open"});
    for (method, uri) in [
        ("PUT", "/api/admin/lobbies/abc"),
        ("PUT", "/api/admin/lobbies/0"),
        ("PUT", "/api/admin/lobbies/999999999"),
        ("DELETE", "/api/admin/lobbies/abc"),
        ("DELETE", "/api/admin/lobbies/999999999"),
    ] {
        let r = c.admin_req(method, uri, Some(body.clone())).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{method} {uri}");
        let ct = r.headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .to_string();
        assert_eq!(ct, "application/problem+json");
    }
}

#[tokio::test]
async fn create_appends_normalizes_and_defaults_flags() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let r = c.add_lobby("  Pro League ", "1,A,2").await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(
        (
            d["name"].as_str(),
            d["type"].as_str(),
            d["position"].as_i64()
        ),
        (Some("Pro League"), Some("A,2,1"), Some(0))
    );
    assert_eq!(
        (d["showMatches"].clone(), d["checkRosterHash"].clone()),
        (json!(true), json!(true))
    );
    let body = json!({"name": "Second", "type": "noStats", "showMatches": false, "checkRosterHash": false});
    let r2 = c.admin_req("POST", "/api/admin/lobbies", Some(body)).await;
    assert_eq!(r2.status, StatusCode::CREATED);
    assert_eq!(r2.body["data"]["position"], 1);
    assert_eq!(r2.body["data"]["showMatches"], false);
    assert_eq!(r2.body["data"]["checkRosterHash"], false);
    let list = c.overview().await;
    assert_eq!(names(&list["lobbies"]), ["Pro League", "Second"]);
}

#[tokio::test]
async fn validation_matrix_is_422() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let long = "x".repeat(49);
    for (name, ty) in [
        ("", "open"),
        ("   ", "open"),
        (long.as_str(), "open"),
        ("ok", ""),
        ("ok", "bogus"),
        ("ok", "A,A"),
        ("ok", "A,,2"),
        ("ok", "open,A"),
        ("ok", "OPEN"),
    ] {
        let r = c.add_lobby(name, ty).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{name:?} {ty:?}"
        );
    }
    let missing = c
        .admin_req("POST", "/api/admin/lobbies", Some(json!({"name": "x"})))
        .await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(names(&c.overview().await["lobbies"]).is_empty());
}

#[tokio::test]
async fn duplicate_names_conflict_case_insensitively() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let first = c.lobby_id("Alpha").await;
    let second = c.lobby_id("Beta").await;
    assert_eq!(
        c.add_lobby("ALPHA", "open").await.status,
        StatusCode::CONFLICT
    );
    let body = json!({"name": "alpha", "type": "open"});
    let r = c
        .admin_req(
            "PUT",
            &format!("/api/admin/lobbies/{second}"),
            Some(body.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    // Renaming a lobby to its own name with different case is fine.
    let own = c
        .admin_req("PUT", &format!("/api/admin/lobbies/{first}"), Some(body))
        .await;
    assert_eq!(own.status, StatusCode::OK);
    assert_eq!(own.body["data"]["name"], "alpha");
}

#[tokio::test]
async fn update_changes_fields_and_validates() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let id = c.lobby_id("Alpha").await;
    let uri = format!("/api/admin/lobbies/{id}");
    let body = json!({"name": "Renamed", "type": "3A,A", "showMatches": false});
    let r = c.admin_req("PUT", &uri, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(
        (d["name"].as_str(), d["type"].as_str()),
        (Some("Renamed"), Some("A,3A"))
    );
    assert_eq!(
        (d["showMatches"].clone(), d["checkRosterHash"].clone()),
        (json!(false), json!(true))
    );
    let bad = c
        .admin_req("PUT", &uri, Some(json!({"name": "x", "type": "zzz"})))
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn twenty_one_lobbies_conflict() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    for i in 0..20 {
        let r = c.add_lobby(&format!("L{i}"), "open").await;
        assert_eq!(r.status, StatusCode::CREATED, "{i}");
    }
    assert_eq!(
        c.add_lobby("L20", "open").await.status,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn delete_compacts_positions_and_keeps_the_last_lobby() {
    let Some(c) = ctx().await else { return };
    c.reset_lobbies().await;
    let a = c.lobby_id("A1").await;
    let b = c.lobby_id("B1").await;
    let d = c.lobby_id("C1").await;
    let r = c
        .admin_req("DELETE", &format!("/api/admin/lobbies/{b}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let list = c.overview().await["lobbies"].clone();
    let rows: Vec<(i64, i64)> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["id"].as_i64().unwrap(), l["position"].as_i64().unwrap()))
        .collect();
    assert_eq!(rows, [(a, 0), (d, 1)]);
    let del = |id: i64| c.admin_req("DELETE", format!("/api/admin/lobbies/{id}").leak(), None);
    assert_eq!(del(a).await.status, StatusCode::NO_CONTENT);
    assert_eq!(del(d).await.status, StatusCode::CONFLICT);
    assert_eq!(names(&c.overview().await["lobbies"]), ["C1"]);
}
