//! Emblem import/serve endpoints (gated by TEST_DATABASE_URL). All remote access goes through a
//! scripted transport: no test can reach football-logos.cc.

mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::emblems::*;
use common::tourney::Ctx;
use common::{send, send_raw};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn patch_json() -> Vec<u8> {
    json!({"teams": [
        {"index": 0, "name": "Real Madrid CF", "abbr": "RMA"},
        {"index": 1, "name": "Zzyzx Rovers", "abbr": "ZZR"},
        {"index": 2, "name": "Argentina", "abbr": "ARG", "kind": "national"},
    ]})
    .to_string()
    .into_bytes()
}

async fn setup(script: Script) -> Option<(Ctx, i64)> {
    let c = emblem_ctx(script).await?;
    let r = c.import("json", &common::unique_name(), patch_json()).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["data"]["id"].as_i64().unwrap();
    Some((c, id))
}

async fn confirm(c: &Ctx, id: i64, items: Value) -> common::Reply {
    let uri = format!("/api/admin/patches/{id}/emblems");
    c.admin_req("PUT", &uri, Some(json!({ "items": items })))
        .await
}

async fn get_emblem(
    c: &Ctx,
    id: i64,
    idx: i64,
    inm: Option<&str>,
) -> (StatusCode, header::HeaderMap, Vec<u8>) {
    let mut b = Request::builder().uri(format!("/api/patches/{id}/teams/{idx}/emblem"));
    if let Some(v) = inm {
        b = b.header(header::IF_NONE_MATCH, v);
    }
    let res = c
        .app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (
        status,
        headers,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}

#[tokio::test]
async fn admin_routes_require_login_and_permission() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    let routes = [
        ("GET", format!("/api/admin/patches/{id}/emblems/proposals")),
        ("PUT", format!("/api/admin/patches/{id}/emblems")),
        ("DELETE", format!("/api/admin/patches/{id}/emblems/0")),
    ];
    for (method, uri) in routes {
        let anon = send(&c.app, method, &uri, Some(json!({})), None).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let user = send_raw(
            &c.app,
            method,
            &uri,
            vec![],
            "application/json",
            Some(&c.user),
        )
        .await;
        assert_eq!(user.status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
}

#[tokio::test]
async fn proposals_match_clubs_and_nationals_and_skip_teams_with_emblem() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    let r = c
        .admin_req(
            "GET",
            &format!("/api/admin/patches/{id}/emblems/proposals"),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let rows = r.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    let by = |i: i64| rows.iter().find(|t| t["teamIndex"] == i).unwrap();
    let rm = &by(0)["candidates"][0];
    assert_eq!(rm["sourcePageUrl"], RM_PAGE);
    assert_eq!(rm["previewUrl"], RM_ASSET);
    assert!(rm["score"].as_f64().unwrap() >= 0.99);
    assert!(by(1)["candidates"].as_array().unwrap().is_empty());
    assert_eq!(by(2)["candidates"][0]["sourcePageUrl"], AR_PAGE);

    let ok = confirm(&c, id, json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}])).await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    let again = c
        .admin_req(
            "GET",
            &format!("/api/admin/patches/{id}/emblems/proposals"),
            None,
        )
        .await;
    assert_eq!(again.body["data"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn confirm_stores_bytes_serves_them_with_etag_and_flags_the_team() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    let r = confirm(
        &c,
        id,
        json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}, {"teamIndex": 2, "sourcePageUrl": AR_PAGE}]),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["data"]["stored"], 2);
    assert_eq!(r.body["data"]["failed"], 0);

    let (status, headers, bytes) = get_emblem(&c, id, 0, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, png(1));
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(headers.contains_key(header::CACHE_CONTROL));
    let etag = headers[header::ETAG].to_str().unwrap().to_string();

    let (status, headers, body) = get_emblem(&c, id, 0, Some(&etag)).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(body.is_empty());
    assert_eq!(headers[header::ETAG].to_str().unwrap(), etag);

    let teams = c.patch_teams(id).await;
    let list = teams.body["data"].as_array().unwrap();
    let t0 = list.iter().find(|t| t["index"] == 0).unwrap();
    let t1 = list.iter().find(|t| t["index"] == 1).unwrap();
    assert_eq!(t0["hasEmblem"], true);
    assert_eq!(t0["emblemVersion"], etag.trim_matches('"'));
    assert_eq!(t1["hasEmblem"], false);

    let (_, source, fetched): (String, String, String) = sqlx::query_as(
        "SELECT content_type, source_url, CAST(fetched_at AS CHAR) FROM evo_patch_emblems \
         WHERE patch_id = ? AND team_index = 0",
    )
    .bind(id)
    .fetch_one(&c.pool)
    .await
    .map(|(a, b, c): (String, String, String)| (a, b, c))
    .unwrap();
    assert_eq!(source, RM_PAGE);
    assert!(!fetched.is_empty());
}

#[tokio::test]
async fn missing_emblem_is_a_404_problem() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    for (pid, idx) in [(id, 0), (id, 99), (999_999_999, 0)] {
        let (status, headers, _) = get_emblem(&c, pid, idx, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    }
    let (status, _, _) = get_emblem(&c, id, -1, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_removes_the_emblem_and_is_audited() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    confirm(&c, id, json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}])).await;
    let uri = format!("/api/admin/patches/{id}/emblems/0");
    assert_eq!(
        c.admin_req("DELETE", &uri, None).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(get_emblem(&c, id, 0, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        c.admin_req("DELETE", &uri, None).await.status,
        StatusCode::NOT_FOUND
    );
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT action FROM evo_audit_log WHERE action IN ('patch.emblems_import','patch.emblem_delete') \
         AND details LIKE ?",
    )
    .bind(format!("patch={id} %"))
    .fetch_all(&c.pool)
    .await
    .unwrap();
    let actions: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert!(actions.contains(&"patch.emblems_import") && actions.contains(&"patch.emblem_delete"));
}

#[tokio::test]
async fn confirm_input_is_validated_at_the_boundary() {
    let script = default_script();
    let Some((c, id)) = setup(script.clone()).await else {
        return;
    };
    let bad = [
        json!([]),
        json!([{"teamIndex": -1, "sourcePageUrl": RM_PAGE}]),
        json!([{"teamIndex": 0, "sourcePageUrl": "https://evil.com/spain/real-madrid/"}]),
        json!([{"teamIndex": 0, "sourcePageUrl": "http://football-logos.cc/spain/real-madrid/"}]),
        json!([{"teamIndex": 0, "sourcePageUrl": RM_ASSET}]),
        json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}, {"teamIndex": 0, "sourcePageUrl": RM_PAGE}]),
        json!((0..26)
            .map(|i| json!({"teamIndex": i, "sourcePageUrl": RM_PAGE}))
            .collect::<Vec<_>>()),
    ];
    for items in bad {
        let r = confirm(&c, id, items.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{items}");
    }
    assert_eq!(script.call_count(), 0, "no remote call for invalid input");
}

#[tokio::test]
async fn confirm_reports_per_item_failures_without_internals() {
    let script = default_script();
    let (bad_png, big) = (
        b"<html>not a png</html>".to_vec(),
        vec![0u8; 3 * 1024 * 1024],
    );
    script.ok(RM_ASSET, bad_png);
    script.ok(AR_ASSET, big);
    let Some((c, id)) = setup(script).await else {
        return;
    };
    let r = confirm(
        &c,
        id,
        json!([
            {"teamIndex": 0, "sourcePageUrl": RM_PAGE},
            {"teamIndex": 2, "sourcePageUrl": AR_PAGE},
            {"teamIndex": 1, "sourcePageUrl": "https://football-logos.cc/spain/not-in-index/"},
            {"teamIndex": 77, "sourcePageUrl": RM_PAGE},
        ]),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let res = r.body["data"]["results"].as_array().unwrap();
    let reason = |i: i64| res.iter().find(|x| x["teamIndex"] == i).unwrap()["reason"].clone();
    assert_eq!(reason(0), "not_png");
    assert_eq!(reason(2), "too_large");
    assert_eq!(reason(1), "not_in_catalogue");
    assert_eq!(reason(77), "team_not_found");
    assert_eq!(r.body["data"]["stored"], 0);
    assert_eq!(get_emblem(&c, id, 0, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn redirect_off_the_allowlist_is_never_followed() {
    let script = default_script();
    script.redirect(RM_ASSET, "https://169.254.169.254/latest/meta-data/");
    let Some((c, id)) = setup(script.clone()).await else {
        return;
    };
    let r = confirm(&c, id, json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}])).await;
    assert_eq!(r.body["data"]["results"][0]["reason"], "download_failed");
    assert!(!script
        .calls
        .lock()
        .unwrap()
        .iter()
        .any(|u| u.contains("169.254")));
    assert!(!r.body.to_string().contains("169.254"));
}

#[tokio::test]
async fn source_down_is_a_502_problem_and_missing_patch_a_404() {
    let script = Script::default();
    let Some((c, id)) = setup(script).await else {
        return;
    };
    let r = c
        .admin_req(
            "GET",
            &format!("/api/admin/patches/{id}/emblems/proposals"),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert_eq!(
        r.body["detail"],
        "the emblem source is not available right now"
    );
    let r = c
        .admin_req(
            "GET",
            "/api/admin/patches/999999999/emblems/proposals",
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn emblems_survive_a_reimport_and_cascade_with_the_patch() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    confirm(&c, id, json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}])).await;
    let name: (String,) = sqlx::query_as("SELECT name FROM evo_patches WHERE id = ?")
        .bind(id)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    let r = c.import("json", &name.0, patch_json()).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(get_emblem(&c, id, 0, None).await.0, StatusCode::OK);
    let d = c
        .admin_req("DELETE", &format!("/api/admin/patches/{id}"), None)
        .await;
    assert_eq!(d.status, StatusCode::NO_CONTENT);
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evo_patch_emblems WHERE patch_id = ?")
        .bind(id)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn tournament_entries_carry_the_emblem_version_of_their_team() {
    let Some((c, id)) = setup(default_script()).await else {
        return;
    };
    let tid = c.create_with_patch(Some(id)).await.body["data"]["id"]
        .as_i64()
        .unwrap();
    let p = c.new_players(2).await;
    let entries = json!({"entries": [
        {"playerId": p[0], "teamIndex": 0}, {"playerId": p[1], "teamIndex": 1}]});
    let uri = format!("/api/admin/tournaments/{tid}/entries");
    assert_eq!(
        c.admin_req("PUT", &uri, Some(entries)).await.status,
        StatusCode::OK
    );
    confirm(&c, id, json!([{"teamIndex": 0, "sourcePageUrl": RM_PAGE}])).await;
    let d = c
        .admin_req("GET", &format!("/api/tournaments/{tid}"), None)
        .await;
    let e = d.body["data"]["entries"].as_array().unwrap().clone();
    let with = e.iter().find(|x| x["teamIndex"] == 0).unwrap();
    let without = e.iter().find(|x| x["teamIndex"] == 1).unwrap();
    assert_eq!(with["emblemVersion"].as_str().map(str::len), Some(16));
    assert_eq!(without["emblemVersion"], json!(null));
}
