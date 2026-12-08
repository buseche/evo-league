use sqlx::MySqlPool;

/// Row needed for credential checks; `pwd` is binary(60) in the legacy schema.
#[derive(Debug, sqlx::FromRow)]
pub struct PlayerRow {
    pub player_id: i32,
    pub name: String,
    pub pwd: Vec<u8>,
    pub approved: Option<String>,
    pub serial6: String,
    pub rejected: i64,
    pub reject_reason: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct SessionRow {
    pub player_id: i32,
    pub name: String,
}

pub struct NewPlayer<'a> {
    pub name: &'a str,
    pub pwd: &'a [u8],
    pub approved: &'a str,
    pub joindate: i64,
    pub email: &'a str,
    pub ip: &'a str,
    pub serial6: &'a str,
    pub hash6: &'a str,
    pub signup: &'a str,
}

pub fn is_unique_violation(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .is_some_and(|d| d.is_unique_violation())
}

// `=` on `name` is case-insensitive through the legacy utf8_general_ci collation, matching
// the UNIQUE KEY, so lookups and duplicate checks agree with the index.
pub async fn find_player_by_name(
    pool: &MySqlPool,
    name: &str,
) -> Result<Option<PlayerRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT player_id, name, pwd, approved, serial6, CAST(rejected AS SIGNED) AS rejected, \
         rejectReason AS reject_reason FROM weblm_players WHERE name = ? LIMIT 1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await
}

pub async fn find_player_by_id(
    pool: &MySqlPool,
    id: i32,
) -> Result<Option<PlayerRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT player_id, name, pwd, approved, serial6, CAST(rejected AS SIGNED) AS rejected, \
         rejectReason AS reject_reason FROM weblm_players WHERE player_id = ? LIMIT 1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn hash6_exists(pool: &MySqlPool, hash6: &str) -> Result<bool, sqlx::Error> {
    let row: Option<(i32,)> =
        sqlx::query_as("SELECT player_id FROM weblm_players WHERE hash6 = ? LIMIT 1")
            .bind(hash6)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}

pub async fn hash6_owner(pool: &MySqlPool, hash6: &str) -> Result<Option<i32>, sqlx::Error> {
    let row: Option<(i32,)> =
        sqlx::query_as("SELECT player_id FROM weblm_players WHERE hash6 = ? LIMIT 1")
            .bind(hash6)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(id,)| id))
}

/// One UPDATE so serial6 and hash6 never disagree, even on non-transactional MyISAM.
pub async fn update_serial(
    pool: &MySqlPool,
    player_id: i32,
    serial6: &str,
    hash6: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE weblm_players SET serial6 = ?, hash6 = ? WHERE player_id = ?")
        .bind(serial6)
        .bind(hash6)
        .bind(player_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Defaults for every other NOT NULL column come from the table definition; `versions` and
/// `defaultversion` are 'H' (PES6) exactly as join.php stores them for PES6-only accounts.
pub async fn insert_player(pool: &MySqlPool, p: &NewPlayer<'_>) -> Result<i32, sqlx::Error> {
    let res = sqlx::query(
        "INSERT INTO weblm_players \
         (name, pwd, approved, joindate, activeDate, mail, ip, versions, defaultversion, serial6, hash6, signup) \
         VALUES (?, ?, ?, ?, ?, ?, ?, 'H', 'H', ?, ?, ?)",
    )
    .bind(p.name)
    .bind(p.pwd)
    .bind(p.approved)
    .bind(p.joindate)
    .bind(p.joindate)
    .bind(p.email)
    .bind(p.ip)
    .bind(p.serial6)
    .bind(p.hash6)
    .bind(p.signup)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i32)
}

/// Legacy ban representation: type 'B', active 'Y', expireDate 0 (permanent) or in the future.
pub async fn is_banned(pool: &MySqlPool, name: &str) -> Result<bool, sqlx::Error> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT id FROM weblm_playerstatus \
         WHERE userName = ? AND `type` = 'B' AND `active` = 'Y' \
         AND (expireDate = 0 OR expireDate > UNIX_TIMESTAMP()) LIMIT 1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await?;
    Ok(row.is_some())
}

pub async fn create_session(
    pool: &MySqlPool,
    token_hash: &str,
    player_id: i32,
    ttl_secs: u64,
) -> Result<(), sqlx::Error> {
    // DB clock on both insert and compare avoids app/DB timezone drift.
    sqlx::query(
        "INSERT INTO evo_sessions (token_hash, player_id, expires_at) \
         VALUES (?, ?, DATE_ADD(NOW(), INTERVAL ? SECOND))",
    )
    .bind(token_hash)
    .bind(player_id)
    .bind(ttl_secs)
    .execute(pool)
    .await?;
    Ok(())
}

/// Live session joined to its player; revoked (unapproved) players resolve to None.
pub async fn find_live_session(
    pool: &MySqlPool,
    token_hash: &str,
) -> Result<Option<SessionRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT p.player_id AS player_id, p.name AS name \
         FROM evo_sessions s JOIN weblm_players p ON p.player_id = s.player_id \
         WHERE s.token_hash = ? AND s.expires_at > NOW() AND p.approved = 'yes'",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
}

pub async fn delete_session(pool: &MySqlPool, token_hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_sessions WHERE token_hash = ?")
        .bind(token_hash)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_other_sessions(
    pool: &MySqlPool,
    player_id: i32,
    keep_hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_sessions WHERE player_id = ? AND token_hash <> ?")
        .bind(player_id)
        .bind(keep_hash)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_expired_sessions(pool: &MySqlPool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM evo_sessions WHERE expires_at <= NOW()")
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

/// One UPDATE so pwd and hash6 change together even on non-transactional MyISAM.
pub async fn update_credentials(
    pool: &MySqlPool,
    player_id: i32,
    pwd: &[u8],
    hash6: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE weblm_players SET pwd = ?, hash6 = COALESCE(?, hash6) WHERE player_id = ?")
        .bind(pwd)
        .bind(hash6)
        .bind(player_id)
        .execute(pool)
        .await?;
    Ok(())
}
