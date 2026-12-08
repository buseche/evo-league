//! /api/me/profile, /api/countries and the owner-only trophies, sanction and personal data.

mod common;

use axum::http::StatusCode;
use common::profiles::{full_profile_body, keys, sorted};
use common::tourney::ctx;
use common::{send, unique_name};
use serde_json::json;

#[tokio::test]
async fn owner_routes_require_a_session() {
    let Some(c) = ctx().await else { return };
    for (method, uri) in [
        ("GET", "/api/me/profile"),
        ("PUT", "/api/me/profile"),
        ("GET", "/api/me/avatar"),
        ("PUT", "/api/me/avatar"),
        ("DELETE", "/api/me/avatar"),
    ] {
        let r = send(&c.app, method, uri, Some(json!({})), None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
}

#[tokio::test]
async fn countries_are_public_and_sorted() {
    let Some(c) = ctx().await else { return };
    let r = send(&c.app, "GET", "/api/countries", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    let list: Vec<String> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert!(list.contains(&"Spain".to_string()));
    let mut sorted_list = list.clone();
    sorted_list.sort();
    assert_eq!(list, sorted_list);
}

#[tokio::test]
async fn fresh_profile_has_the_full_private_shape() {
    let Some(c) = ctx().await else { return };
    let d = c.get_me(&c.user).await;
    assert_eq!(
        keys(&d),
        sorted(&[
            "id",
            "name",
            "alias",
            "message",
            "nationality",
            "country",
            "favTeams",
            "avatarUrl",
            "serial",
            "sixProfiles",
            "tournamentRecord",
            "trophies",
            "sanction"
        ])
    );
    assert_eq!(d["avatarUrl"], json!(null));
    assert_eq!(d["sanction"], json!(null));
    assert_eq!(d["favTeams"], json!([null, null]));
    assert_eq!(
        keys(&d["trophies"]),
        sorted(&["seasonMedals", "tournamentTitles", "awards"])
    );
}

#[tokio::test]
async fn put_writes_personal_data_to_the_legacy_row() {
    let Some(c) = ctx().await else { return };
    c.new_patch(&[(0, "Alpha"), (2, "Beta")]).await;
    let mut body = full_profile_body();
    body["favTeam1"] = json!(0);
    body["favTeam2"] = json!(2);
    let r = c.put_profile(&c.user, body).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (alias, msg, nat, country): (String, String, String, Option<String>) = sqlx::query_as(
        "SELECT alias, message, nationality, country FROM weblm_players WHERE player_id = ?",
    )
    .bind(c.user_id)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(
        (
            alias.as_str(),
            msg.as_str(),
            nat.as_str(),
            country.as_deref()
        ),
        ("Zizou", "hola", "Spain", Some("France"))
    );
    let d = c.get_me(&c.user).await;
    assert_eq!(d["alias"], "Zizou");
    assert_eq!(d["favTeams"][0]["index"], 0);
    assert_eq!(d["favTeams"][1]["index"], 2);
    assert!(d["favTeams"][0]["name"].is_string());

    let cleared = c
        .put_profile(&c.user, json!({"alias": "", "message": ""}))
        .await;
    assert_eq!(cleared.status, StatusCode::OK);
    let d = c.get_me(&c.user).await;
    assert_eq!(d["alias"], "");
    assert_eq!(d["favTeams"], json!([null, null]));
    assert_eq!(d["nationality"], "");
}

#[tokio::test]
async fn put_validates_lengths_lists_and_teams() {
    let Some(c) = ctx().await else { return };
    c.new_patch(&[(0, "Alpha"), (2, "Beta")]).await;
    let bad = [
        json!({"alias": "x".repeat(21)}),
        json!({"message": "x".repeat(41)}),
        json!({"alias": "a\nb"}),
        json!({"alias": "<script>x</script>"}),
        json!({"alias": "a&b"}),
        json!({"message": "say \"hi\""}),
        json!({"message": "it's"}),
        json!({"message": "a`b"}),
        json!({"alias": "boom \u{1F600}"}),
        json!({"message": "\u{1F600}"}),
        json!({"alias": "ab\u{202E}cd"}),
        json!({"message": "zero\u{200B}width"}),
        json!({"alais": "typo"}),
        json!({"nationality": "Narnia"}),
        json!({"country": "Narnia"}),
        json!({"favTeam1": 987_654}),
        json!({"favTeam1": 0, "favTeam2": 0}),
        json!({"favTeam1": -1}),
        json!({"alias": 5}),
    ];
    for body in bad {
        let r = c.put_profile(&c.user, body.clone()).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let ok = c
        .put_profile(
            &c.user,
            json!({"alias": "x".repeat(20), "message": "ñ".repeat(40)}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
}

#[tokio::test]
async fn put_only_touches_the_authenticated_player() {
    let Some(c) = ctx().await else { return };
    let (other, _) = c.session_player().await;
    let mut body = full_profile_body();
    body["playerId"] = json!(other);
    body["id"] = json!(other);
    // Identity keys are unknown fields: refused, and never honoured over the session.
    let r = c.put_profile(&c.user, body).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let (alias,): (String,) = sqlx::query_as("SELECT alias FROM weblm_players WHERE player_id = ?")
        .bind(other)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(alias, "");
    let r = send(
        &c.app,
        "PUT",
        "/api/me/profile",
        Some(json!({})),
        Some("evo_session=bogus"),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn trophies_collect_medals_awards_titles_and_sanction() {
    let Some(c) = ctx().await else { return };
    let (id, cookie) = c.session_player().await;
    for (season, pos) in [(2, 1), (3, 6), (4, 7), (5, 0)] {
        sqlx::query(
            "INSERT INTO six_history (playerId, profileId, season, position) VALUES (?, 1, ?, ?)",
        )
        .bind(id)
        .bind(season)
        .bind(pos)
        .execute(&c.pool)
        .await
        .unwrap();
    }
    sqlx::query("INSERT INTO weblm_awards (type, playerId, leagueId, profileImage, titleText) VALUES ('B', ?, 0, 'epl.gif', 'EPL winner')")
        .bind(id)
        .execute(&c.pool)
        .await
        .unwrap();
    let name = unique_name();
    sqlx::query("INSERT INTO weblm_playerstatus (userId, userName, `type`, `active`, `date`, expireDate, forumLink, reason) VALUES (?, ?, 'B', 'Y', 1, 0, '', 'cheating')")
        .bind(id)
        .bind(&name)
        .execute(&c.pool)
        .await
        .unwrap();

    let d = c.get_me(&cookie).await;
    let medals = d["trophies"]["seasonMedals"].as_array().unwrap();
    let got: Vec<(i64, i64)> = medals
        .iter()
        .map(|m| {
            (
                m["season"].as_i64().unwrap(),
                m["position"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(got, vec![(2, 1), (3, 6)]);
    let awards = d["trophies"]["awards"].as_array().unwrap();
    assert_eq!(awards.len(), 1);
    assert_eq!(awards[0]["title"], "EPL winner");
    assert_eq!(d["sanction"]["type"], "ban");
    assert_eq!(d["sanction"]["reason"], "cheating");
}

#[tokio::test]
async fn tournament_titles_come_from_finished_podiums() {
    let Some(c) = ctx().await else { return };
    let (a, cookie_a) = c.session_player().await;
    let (b, cookie_b) = c.session_player().await;
    let r = c.create_fmt(1, 2, json!({"finalFormat": "none"})).await;
    let tid = r.body["data"]["id"].as_i64().unwrap();
    assert_eq!(c.set_entries(tid, &[a, b]).await.status, StatusCode::OK);
    assert_eq!(c.draw(tid, "seeded").await.status, StatusCode::OK);
    c.play_all_groups(tid).await;
    let d = c.detail(tid).await;
    assert_eq!(d["tournament"]["status"], "finished");
    let entry_of = |p: i32| {
        d["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["playerId"].as_i64() == Some(i64::from(p)))
            .unwrap()["id"]
            .as_i64()
            .unwrap()
    };
    let (winner_cookie, loser_cookie, loser_pos) =
        if d["podium"]["first"].as_i64() == Some(entry_of(a)) {
            (&cookie_a, &cookie_b, 2)
        } else {
            (&cookie_b, &cookie_a, 2)
        };
    let titles = c.get_me(winner_cookie).await["trophies"]["tournamentTitles"].clone();
    assert_eq!(titles.as_array().unwrap().len(), 1);
    assert_eq!(titles[0]["tournamentId"], tid);
    assert_eq!(titles[0]["position"], 1);
    let titles = c.get_me(loser_cookie).await["trophies"]["tournamentTitles"].clone();
    assert_eq!(titles[0]["position"], loser_pos);
}

#[tokio::test]
async fn rejected_text_and_typos_leave_the_stored_profile_untouched() {
    let Some(c) = ctx().await else { return };
    let ok = c.put_profile(&c.user, full_profile_body()).await;
    assert_eq!(ok.status, StatusCode::OK);
    for body in [
        json!({"alias": "<b>x</b>", "message": "fine"}),
        json!({"alais": "typo"}),
    ] {
        let r = c.put_profile(&c.user, body).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(r.body["error"]["message"].is_string() || r.body["detail"].is_string());
    }
    let d = c.get_me(&c.user).await;
    assert_eq!(
        (d["alias"].as_str(), d["message"].as_str()),
        (Some("Zizou"), Some("hola"))
    );
}

#[tokio::test]
async fn a_corrupt_finished_tournament_is_skipped_not_fatal() {
    let Some(c) = ctx().await else { return };
    let (a, cookie_a) = c.session_player().await;
    let (b, _) = c.session_player().await;
    let mut ids = Vec::new();
    for _ in 0..2 {
        let r = c.create_fmt(1, 2, json!({"finalFormat": "none"})).await;
        let tid = r.body["data"]["id"].as_i64().unwrap();
        assert_eq!(c.set_entries(tid, &[a, b]).await.status, StatusCode::OK);
        assert_eq!(c.draw(tid, "seeded").await.status, StatusCode::OK);
        c.play_all_groups(tid).await;
        ids.push(tid);
    }
    let broken = c.detail(ids[1]).await;
    let entry = broken["entries"][0]["id"].as_i64().unwrap();
    sqlx::query(
        "INSERT INTO evo_tournament_matches (tournament_id, stage, group_label, `round`, `slot`, \
         home_entry_id, away_entry_id, home_score, away_score, status) \
         VALUES (?, 'group', ?, 99, 1, ?, ?, 1, 1, 'played')",
    )
    .bind(ids[1])
    .bind(broken["entries"][0]["groupLabel"].as_str().unwrap_or("A"))
    .bind(entry)
    .bind(entry)
    .execute(&c.pool)
    .await
    .unwrap();
    let r = send(&c.app, "GET", "/api/me/profile", None, Some(&cookie_a)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let titles = r.body["data"]["trophies"]["tournamentTitles"]
        .as_array()
        .unwrap();
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0]["tournamentId"], ids[0]);
}

#[tokio::test]
async fn teams_list_requires_a_session() {
    let Some(c) = ctx().await else { return };
    let r = send(&c.app, "GET", "/api/teams", None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn teams_list_is_readable_by_a_plain_member_with_newest_names() {
    let Some(c) = ctx().await else { return };
    c.new_patch(&[(7001, "Old Name"), (7002, "Other")]).await;
    c.new_patch(&[(7001, "New Name")]).await;
    let (_, cookie) = c.session_player().await;
    let r = send(&c.app, "GET", "/api/teams", None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let list = r.body["data"].as_array().unwrap();
    let find = |i: i64| list.iter().filter(|t| t["index"] == i).collect::<Vec<_>>();
    assert_eq!(find(7001).len(), 1, "one row per index");
    assert_eq!(find(7001)[0]["name"], "New Name");
    assert_eq!(find(7002)[0]["name"], "Other");
    assert_eq!(keys(find(7001)[0]), sorted(&["index", "name", "abbr"]));
    let indexes: Vec<i64> = list.iter().map(|t| t["index"].as_i64().unwrap()).collect();
    assert!(indexes.windows(2).all(|w| w[0] < w[1]), "sorted by index");
}
