//! Patch-import fixtures: synthetic and real option files plus upload helpers on `Ctx`.
#![allow(dead_code)]

use axum::http::StatusCode;
use evo_next::patches::option_file::test_support::SyntheticFile;
use serde_json::{json, Value};

use super::tourney::Ctx;
use super::{send_raw, unique_name, Reply};

const REAL_FILE: &str = "../../op_files/Pro Evolution CONMEBOL/save/folder1/KONAMI-WIN32PES6OPT";

/// Two clubs (slots 0 and 2) and two players; `extra_club` adds slot 5 for replace tests.
pub fn synthetic_of(extra_club: bool) -> Vec<u8> {
    let mut f = SyntheticFile::new()
        .club(0, "Boca Juniors", "BOC")
        .club(2, "Pe\u{f1}arol", "PEN")
        .player(1, "R. Riquelme", "RIQUELME")
        .player(2, "L. Suarez", "SUAREZ")
        .club_squad(0, &[1]);
    if extra_club {
        f = f.club(5, "Nacional", "NAC");
    }
    f.seal()
}

pub fn real_of() -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(REAL_FILE);
    let bytes = std::fs::read(&path).ok();
    if bytes.is_none() {
        println!(
            "skipping: real option file not present at {}",
            path.display()
        );
    }
    bytes
}

pub fn teams_json(teams: &[(i64, &str)]) -> Vec<u8> {
    let list: Vec<Value> = teams
        .iter()
        .map(|(i, n)| json!({"index": i, "name": n, "abbr": "ABC"}))
        .collect();
    json!({"teams": list}).to_string().into_bytes()
}

impl Ctx {
    pub async fn upload(&self, method: &str, uri: &str, body: Vec<u8>) -> Reply {
        send_raw(
            &self.app,
            method,
            uri,
            body,
            "application/octet-stream",
            Some(&self.admin),
        )
        .await
    }

    pub async fn import(&self, format: &str, name: &str, body: Vec<u8>) -> Reply {
        let uri = format!("/api/admin/patches?format={format}&name={name}");
        self.upload("POST", &uri, body).await
    }

    /// Imports a JSON patch under a fresh name and returns (id, name).
    pub async fn new_patch(&self, teams: &[(i64, &str)]) -> (i64, String) {
        let name = unique_name();
        let r = self.import("json", &name, teams_json(teams)).await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        (r.body["data"]["id"].as_i64().unwrap(), name)
    }

    pub async fn patch_teams(&self, id: i64) -> Reply {
        self.admin_req("GET", &format!("/api/admin/patches/{id}/teams"), None)
            .await
    }

    pub async fn create_with_patch(&self, patch_id: Option<i64>) -> Reply {
        let mut body =
            json!({"name": "Cup", "numGroups": 2, "qualifiersPerGroup": 2, "groupLegs": 1});
        if let Some(p) = patch_id {
            body["patchId"] = json!(p);
        }
        self.admin_req("POST", "/api/admin/tournaments", Some(body))
            .await
    }
}
