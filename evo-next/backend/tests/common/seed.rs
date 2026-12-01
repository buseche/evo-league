//! Row builders for the legacy six_* tables (MyISAM, so no transactions: tests isolate by
//! using fresh users/profiles and never asserting on global counts).
use sqlx::MySqlPool;

pub async fn profile(
    pool: &MySqlPool,
    user_id: i32,
    name: &str,
    ordinal: i32,
    deleted: i32,
) -> i64 {
    insert_profile(
        pool,
        user_id,
        name,
        ordinal,
        deleted,
        (1500, 120, 3, 2, 7200),
    )
    .await
}

/// stats = (rating, points, rank, disconnects, seconds_played)
pub async fn insert_profile(
    pool: &MySqlPool,
    user_id: i32,
    name: &str,
    ordinal: i32,
    deleted: i32,
    stats: (i32, i32, i32, i32, i64),
) -> i64 {
    let res = sqlx::query(
        "INSERT INTO six_profiles (user_id, name, ordinal, deleted, rating, points, `rank`, \
         disconnects, seconds_played) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(name)
    .bind(ordinal)
    .bind(deleted)
    .bind(stats.0)
    .bind(stats.1)
    .bind(stats.2)
    .bind(stats.3)
    .bind(stats.4)
    .execute(pool)
    .await
    .unwrap();
    res.last_insert_id() as i64
}

pub struct MatchSeed<'a> {
    pub played_at: i64,
    pub lobby: &'a str,
    pub minutes: i32,
    pub score: (i32, i32),
    pub hashes: (&'a str, &'a str),
    pub teams: (i32, i32),
    /// Players on both sides combined, as Sixserver stores it (2 = a 1v1).
    pub participants: i32,
}

impl Default for MatchSeed<'_> {
    fn default() -> Self {
        Self {
            played_at: 1_700_000_000,
            lobby: "Lobby A",
            minutes: 10,
            score: (1, 0),
            hashes: ("", ""),
            teams: (-1, -1),
            participants: 2,
        }
    }
}

pub async fn insert_match(pool: &MySqlPool, m: &MatchSeed<'_>) -> i64 {
    let res = sqlx::query(
        "INSERT INTO six_matches (score_home, score_away, hashHome, hashAway, team_id_home, \
         team_id_away, lobbyName, minutes, numParticipants, played_on) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, FROM_UNIXTIME(?))",
    )
    .bind(m.score.0)
    .bind(m.score.1)
    .bind(m.hashes.0)
    .bind(m.hashes.1)
    .bind(m.teams.0)
    .bind(m.teams.1)
    .bind(m.lobby)
    .bind(m.minutes)
    .bind(m.participants)
    .bind(m.played_at)
    .execute(pool)
    .await
    .unwrap();
    res.last_insert_id() as i64
}

/// diffs = (pointsDiff, ratingDiff)
pub async fn played(
    pool: &MySqlPool,
    match_id: i64,
    profile_id: i64,
    home: bool,
    diffs: (i32, i32),
) {
    sqlx::query(
        "INSERT INTO six_matches_played (match_id, profile_id, home, pointsDiff, ratingDiff) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(match_id)
    .bind(profile_id)
    .bind(i32::from(home))
    .bind(diffs.0)
    .bind(diffs.1)
    .execute(pool)
    .await
    .unwrap();
}

pub async fn patch(pool: &MySqlPool, hash: &str) -> i64 {
    let res = sqlx::query("INSERT INTO six_patches (hash, name) VALUES (?, 'p')")
        .bind(hash)
        .execute(pool)
        .await
        .unwrap();
    res.last_insert_id() as i64
}

pub async fn map_team(pool: &MySqlPool, patch_id: i64, six_team_id: i32, ladder_team_id: i32) {
    sqlx::query("INSERT INTO six_teams (patchId, sixTeamId, ladderTeamId) VALUES (?, ?, ?)")
        .bind(patch_id)
        .bind(six_team_id)
        .bind(ladder_team_id)
        .execute(pool)
        .await
        .unwrap();
}

/// Approved player straight into weblm_players (skips bcrypt); cannot log in.
pub async fn approved_player(pool: &MySqlPool, name: &str) -> i32 {
    insert_player(pool, name, "yes").await
}

pub async fn insert_player(pool: &MySqlPool, name: &str, approved: &str) -> i32 {
    let res = sqlx::query(
        "INSERT INTO weblm_players (name, pwd, approved) VALUES (?, REPEAT('x', 60), ?)",
    )
    .bind(name)
    .bind(approved)
    .execute(pool)
    .await
    .unwrap();
    res.last_insert_id() as i32
}
