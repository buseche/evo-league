//! Preview/import of option files, CSV and JSON through /api/admin/patches (gated by
//! TEST_DATABASE_URL).

mod common;

use axum::http::StatusCode;
use common::patches::{real_of, synthetic_of, teams_json};
use common::tourney::ctx;
use common::unique_name;
use evo_next::patches::option_file::{parse_option_file, TeamKind};
use serde_json::json;

const WARNING_START: &str = "Los nombres de selecciones";

#[tokio::test]
async fn synthetic_option_file_preview_does_not_write() {
    let Some(c) = ctx().await else { return };
    let bytes = synthetic_of(false);
    let parsed = parse_option_file(&bytes).unwrap();
    let before = c.admin_req("GET", "/api/admin/patches", None).await.body["data"]
        .as_array()
        .unwrap()
        .len();
    let r = c
        .upload("POST", "/api/admin/patches/preview?format=of", bytes)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let d = &r.body["data"];
    assert_eq!(d["format"], "of");
    assert_eq!(d["teamCount"], parsed.teams.len());
    assert_eq!(d["playerCount"], 2);
    assert_eq!(
        d["teams"].as_array().unwrap().len(),
        parsed.teams.len().min(200)
    );
    assert!(d["warnings"][0]
        .as_str()
        .unwrap()
        .starts_with(WARNING_START));
    let after = c.admin_req("GET", "/api/admin/patches", None).await.body["data"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(before, after);
}

#[tokio::test]
async fn national_warning_is_only_for_option_files() {
    let Some(c) = ctx().await else { return };
    let r = c
        .upload(
            "POST",
            "/api/admin/patches/preview?format=json",
            teams_json(&[(1, "A")]),
        )
        .await;
    assert_eq!(r.body["data"]["warnings"], json!([]));
    let csv = b"team_index,name,kind\n1,A,national\n".to_vec();
    let r = c
        .upload("POST", "/api/admin/patches/preview?format=csv", csv)
        .await;
    assert_eq!(r.body["data"]["warnings"], json!([]));
}

#[tokio::test]
async fn synthetic_import_replace_keeps_id_without_duplicates() {
    let Some(c) = ctx().await else { return };
    let name = unique_name();
    let hash = "ABCDEF0123456789ABCDEF0123456789";
    let uri = format!("/api/admin/patches?format=of&name=%20{name}%20&sixPatchHash={hash}");
    let first = c.upload("POST", &uri, synthetic_of(false)).await;
    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.body);
    let d = &first.body["data"];
    assert_eq!(d["name"], name);
    assert_eq!(d["sixPatchHash"], hash.to_lowercase());
    let (id, teams) = (d["id"].as_i64().unwrap(), d["teamCount"].as_i64().unwrap());
    let again = c.import("of", &name, synthetic_of(true)).await;
    assert_eq!(again.status, StatusCode::CREATED, "{:?}", again.body);
    assert_eq!(again.body["data"]["id"], id);
    assert_eq!(again.body["data"]["teamCount"], teams + 1);
    assert_eq!(again.body["data"]["sixPatchHash"], json!(null));
    let (rows,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evo_patch_teams WHERE patch_id = ?")
        .bind(id)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(rows, teams + 1);
    let list = c.admin_req("GET", "/api/admin/patches", None).await;
    let same: Vec<_> = list.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["name"] == name)
        .collect();
    assert_eq!(same.len(), 1);
}

#[tokio::test]
async fn real_option_file_imports_clubs_then_nations() {
    let Some(c) = ctx().await else { return };
    let Some(bytes) = real_of() else { return };
    let parsed = parse_option_file(&bytes).unwrap();
    let nations = parsed
        .teams
        .iter()
        .filter(|t| t.kind == TeamKind::National)
        .count();
    let name = unique_name();
    let r = c.import("of", &name, bytes.clone()).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["data"]["id"].as_i64().unwrap();
    assert_eq!(r.body["data"]["teamCount"], parsed.teams.len());
    assert_eq!(r.body["data"]["playerCount"], parsed.players.len());
    let t = c.patch_teams(id).await.body["data"]
        .as_array()
        .unwrap()
        .clone();
    let clubs = t.iter().filter(|x| x["kind"] == "club").count();
    assert_eq!((clubs, t.len() - clubs), (140, nations));
    assert!(t[..clubs].iter().all(|x| x["kind"] == "club"));
    let idx = |x: &serde_json::Value| x["index"].as_i64().unwrap();
    assert!(t[..clubs].windows(2).all(|w| idx(&w[0]) < idx(&w[1])));
    assert!(t[clubs..].windows(2).all(|w| idx(&w[0]) < idx(&w[1])));
    let again = c.import("of", &name, bytes).await;
    assert_eq!(again.body["data"]["id"], id);
    assert_eq!(again.body["data"]["teamCount"], parsed.teams.len());
    assert_eq!(again.body["data"]["playerCount"], parsed.players.len());
}

#[tokio::test]
async fn csv_comma_semicolon_and_bom() {
    let Some(c) = ctx().await else { return };
    let comma = b"team_index,name,abbreviation,kind\r\n1,Boca,BOC,club\r\n2,Chile,CHI,national\r\n"
        .to_vec();
    let r = c.import("csv", &unique_name(), comma).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["data"]["teamCount"], 2);
    let mut semi = vec![0xEF, 0xBB, 0xBF];
    semi.extend_from_slice("team_index;name;abbreviation\n7;Pe\u{f1}arol;PEN\n".as_bytes());
    let r = c.import("csv", &unique_name(), semi).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["data"]["id"].as_i64().unwrap();
    let teams = c.patch_teams(id).await.body["data"].clone();
    assert_eq!(teams[0]["name"], "Pe\u{f1}arol");
    assert_eq!(teams[0]["kind"], "club");
}

#[tokio::test]
async fn csv_bad_kind_names_the_line() {
    let Some(c) = ctx().await else { return };
    let csv = b"team_index,name,kind\n1,A,club\n2,B,classic\n".to_vec();
    let r = c.import("csv", &unique_name(), csv).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body["detail"].as_str().unwrap().contains("line 3"));
}

#[tokio::test]
async fn json_with_players_stores_team_links() {
    let Some(c) = ctx().await else { return };
    let body = json!({
        "teams": [{"index": 10, "name": "A", "abbr": "AAA"}, {"index": 11, "name": "B", "kind": "national"}],
        "players": [{"index": 1, "name": "P", "shirtName": "PP", "teamIndex": 10}, {"index": 2, "name": "Q"}]
    });
    let r = c
        .import("json", &unique_name(), body.to_string().into_bytes())
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        (
            r.body["data"]["teamCount"].as_i64(),
            r.body["data"]["playerCount"].as_i64()
        ),
        (Some(2), Some(2))
    );
    let id = r.body["data"]["id"].as_i64().unwrap();
    let (team,): (Option<i64>,) = sqlx::query_as(
        "SELECT CAST(team_index AS SIGNED) FROM evo_patch_players WHERE patch_id = ? AND player_index = 1",
    )
    .bind(id)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(team, Some(10));
}
