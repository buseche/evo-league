//! Persistence for the profile page. Personal text lives in the legacy weblm_players row; team
//! picks and the avatar live in evo_player_profiles. Every write is keyed by the caller's id.
use sqlx::MySqlPool;

#[derive(Debug, sqlx::FromRow)]
pub struct PersonalRow {
    pub id: i64,
    pub name: String,
    pub alias: String,
    pub message: String,
    pub nationality: String,
    pub country: String,
    pub serial: Option<String>,
}

#[derive(Debug, Default, sqlx::FromRow)]
pub struct ExtrasRow {
    pub fav_team_1: Option<i64>,
    pub fav_team_2: Option<i64>,
    pub avatar_etag: Option<String>,
}

/// Mime, etag and bytes come from one row so the validator always matches the body.
#[derive(Debug, sqlx::FromRow)]
pub struct AvatarRow {
    pub avatar_mime: String,
    pub avatar_etag: String,
    pub avatar_data: Vec<u8>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct TeamRow {
    pub team_index: i64,
    pub name: String,
    pub abbr: String,
}

/// Only approved members have a profile page, so pending or rejected ids look absent.
pub async fn find_personal(pool: &MySqlPool, id: i32) -> Result<Option<PersonalRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(player_id AS SIGNED) AS id, name, alias, message, nationality, \
         COALESCE(country, '') AS country, \
         NULLIF(serial6, '') AS serial FROM weblm_players \
         WHERE player_id = ? AND approved = 'yes'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn update_personal(
    pool: &MySqlPool,
    id: i32,
    alias: &str,
    message: &str,
    nationality: &str,
    country: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE weblm_players SET alias = ?, message = ?, nationality = ?, \
         country = NULLIF(?, '') WHERE player_id = ?",
    )
    .bind(alias)
    .bind(message)
    .bind(nationality)
    .bind(country)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_extras(pool: &MySqlPool, id: i32) -> Result<ExtrasRow, sqlx::Error> {
    let row = sqlx::query_as(
        "SELECT CAST(fav_team_1 AS SIGNED) AS fav_team_1, CAST(fav_team_2 AS SIGNED) AS fav_team_2, \
         avatar_etag FROM evo_player_profiles WHERE player_id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.unwrap_or_default())
}

pub async fn set_fav_teams(
    pool: &MySqlPool,
    id: i32,
    teams: [Option<u32>; 2],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_player_profiles (player_id, fav_team_1, fav_team_2, updated_at) \
         VALUES (?, ?, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE fav_team_1 = VALUES(fav_team_1), \
         fav_team_2 = VALUES(fav_team_2), updated_at = VALUES(updated_at)",
    )
    .bind(id)
    .bind(teams[0])
    .bind(teams[1])
    .execute(pool)
    .await?;
    Ok(())
}

/// The team picks are patch team indexes; the newest patch that has the index names it.
pub async fn find_team(pool: &MySqlPool, index: u32) -> Result<Option<TeamRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(team_index AS SIGNED) AS team_index, name, abbr FROM evo_patch_teams \
         WHERE team_index = ? ORDER BY patch_id DESC LIMIT 1",
    )
    .bind(index)
    .fetch_optional(pool)
    .await
}

/// Every selectable team: one row per index, named by the newest patch that has it (same rule
/// as `find_team`).
pub async fn list_teams(pool: &MySqlPool) -> Result<Vec<TeamRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(t.team_index AS SIGNED) AS team_index, t.name, t.abbr FROM evo_patch_teams t \
         WHERE t.patch_id = (SELECT MAX(n.patch_id) FROM evo_patch_teams n \
         WHERE n.team_index = t.team_index) ORDER BY t.team_index",
    )
    .fetch_all(pool)
    .await
}

pub async fn set_avatar(
    pool: &MySqlPool,
    id: i32,
    mime: &str,
    data: &[u8],
    etag: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_player_profiles (player_id, avatar_mime, avatar_data, avatar_etag, updated_at) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE avatar_mime = VALUES(avatar_mime), \
         avatar_data = VALUES(avatar_data), avatar_etag = VALUES(avatar_etag), \
         updated_at = VALUES(updated_at)",
    )
    .bind(id)
    .bind(mime)
    .bind(data)
    .bind(etag)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn clear_avatar(pool: &MySqlPool, id: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_player_profiles SET avatar_mime = NULL, avatar_data = NULL, \
         avatar_etag = NULL, updated_at = UTC_TIMESTAMP() WHERE player_id = ?",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_avatar(pool: &MySqlPool, id: i32) -> Result<Option<AvatarRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT avatar_mime, avatar_etag, avatar_data FROM evo_player_profiles \
         WHERE player_id = ? AND avatar_data IS NOT NULL AND avatar_mime IS NOT NULL \
         AND avatar_etag IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}
