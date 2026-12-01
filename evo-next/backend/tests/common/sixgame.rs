//! Helpers for tests that seed Sixserver games and run the auto-linker.
#![allow(dead_code)]

use super::seed::{self, MatchSeed};
use super::tourney::Ctx;
use super::unique_name;

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

pub struct Duel {
    pub tid: i64,
    pub players: Vec<i32>,
    pub profiles: Vec<i64>,
}

/// Tournament with `n` players (1 group, q=2) plus one Sixserver profile per player.
pub async fn duel(c: &Ctx, n: usize, legs: i64, starts: Option<&str>) -> Duel {
    let tid = c.create(1, 2, legs, starts).await;
    let players = c.new_players(n).await;
    c.set_entries(tid, &players).await;
    assert_eq!(c.draw(tid, "seeded").await.status, 200);
    let mut profiles = Vec::new();
    for p in &players {
        let name = format!("{}{}", &unique_name()[..12], p % 1000);
        profiles.push(seed::profile(&c.pool, *p, &name, 0, 0).await);
    }
    Duel {
        tid,
        players,
        profiles,
    }
}

/// Plays a six game between profile indexes; `home` is the six-home profile.
pub async fn game(
    c: &Ctx,
    d: &Duel,
    home: usize,
    away: usize,
    score: (i32, i32),
    at: i64,
    participants: i32,
) -> i64 {
    let id = seed::insert_match(
        &c.pool,
        &MatchSeed {
            score,
            played_at: at,
            participants,
            ..Default::default()
        },
    )
    .await;
    seed::played(&c.pool, id, d.profiles[home], true, (0, 0)).await;
    seed::played(&c.pool, id, d.profiles[away], false, (0, 0)).await;
    id
}

pub async fn six_link(c: &Ctx, match_id: i64) -> Option<i64> {
    let (v,): (Option<i64>,) = sqlx::query_as(
        "SELECT CAST(six_match_id AS SIGNED) FROM evo_tournament_matches WHERE id = ?",
    )
    .bind(match_id)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    v
}

pub fn fmt_utc(epoch: i64) -> String {
    let days = epoch.div_euclid(86_400);
    let secs = epoch.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}
