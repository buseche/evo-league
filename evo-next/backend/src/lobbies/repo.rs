//! evo_lobbies / evo_lobbies_active persistence. Functions take a bare connection so they run
//! on a pooled connection or inside a transaction. `position` is backticked defensively: it is
//! also a MySQL function name.
use sqlx::MySqlConnection;

use super::input::LobbyInput;

#[derive(Debug, sqlx::FromRow)]
pub struct LobbyRow {
    pub id: i64,
    pub position: i64,
    pub name: String,
    pub lobby_type: String,
    pub show_matches: i64,
    pub check_roster_hash: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ActiveRow {
    pub position: i64,
    pub name: String,
    pub lobby_type: String,
    pub show_matches: i64,
    pub check_roster_hash: i64,
    pub source: String,
    pub started_at: String,
}

const LOBBY_SELECT: &str =
    "SELECT CAST(id AS SIGNED) AS id, CAST(`position` AS SIGNED) AS position, \
     name, lobby_type, CAST(show_matches AS SIGNED) AS show_matches, \
     CAST(check_roster_hash AS SIGNED) AS check_roster_hash FROM evo_lobbies";

pub async fn list_lobbies(conn: &mut MySqlConnection) -> Result<Vec<LobbyRow>, sqlx::Error> {
    sqlx::query_as(&format!("{LOBBY_SELECT} ORDER BY `position`, id"))
        .fetch_all(conn)
        .await
}

/// Locks every row: the table has at most 20 rows and all writers need a consistent view of
/// the whole list (count limit, name uniqueness, last-row guard, positions).
pub async fn lock_lobbies(conn: &mut MySqlConnection) -> Result<Vec<LobbyRow>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{LOBBY_SELECT} ORDER BY `position`, id FOR UPDATE"
    ))
    .fetch_all(conn)
    .await
}

pub async fn list_active(conn: &mut MySqlConnection) -> Result<Vec<ActiveRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(`position` AS SIGNED) AS position, name, lobby_type, \
                CAST(show_matches AS SIGNED) AS show_matches, \
                CAST(check_roster_hash AS SIGNED) AS check_roster_hash, source, \
                DATE_FORMAT(started_at, '%Y-%m-%dT%H:%i:%sZ') AS started_at \
         FROM evo_lobbies_active ORDER BY `position`",
    )
    .fetch_all(conn)
    .await
}

pub async fn insert_lobby(
    conn: &mut MySqlConnection,
    input: &LobbyInput,
    position: i64,
) -> Result<i64, sqlx::Error> {
    let res = sqlx::query(
        "INSERT INTO evo_lobbies \
         (`position`, name, lobby_type, show_matches, check_roster_hash, updated_at) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP())",
    )
    .bind(position)
    .bind(&input.name)
    .bind(&input.lobby_type)
    .bind(input.show_matches)
    .bind(input.check_roster_hash)
    .execute(conn)
    .await?;
    Ok(res.last_insert_id() as i64)
}

pub async fn update_lobby(
    conn: &mut MySqlConnection,
    id: i64,
    input: &LobbyInput,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_lobbies SET name = ?, lobby_type = ?, show_matches = ?, \
         check_roster_hash = ?, updated_at = UTC_TIMESTAMP() WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.lobby_type)
    .bind(input.show_matches)
    .bind(input.check_roster_hash)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn delete_lobby(conn: &mut MySqlConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_lobbies WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn set_position(
    conn: &mut MySqlConnection,
    id: i64,
    position: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_lobbies SET `position` = ?, updated_at = UTC_TIMESTAMP() WHERE id = ?")
        .bind(position)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Rewrites positions as 0..n-1 following the given id order. `position` has no unique key,
/// so intermediate states cannot collide.
pub async fn write_positions(conn: &mut MySqlConnection, ids: &[i64]) -> Result<(), sqlx::Error> {
    for (index, id) in ids.iter().enumerate() {
        set_position(conn, *id, index as i64).await?;
    }
    Ok(())
}

pub async fn copy_active_into_lobbies(conn: &mut MySqlConnection) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_lobbies \
         (`position`, name, lobby_type, show_matches, check_roster_hash, updated_at) \
         SELECT `position`, name, lobby_type, show_matches, check_roster_hash, UTC_TIMESTAMP() \
         FROM evo_lobbies_active ORDER BY `position`",
    )
    .execute(conn)
    .await?;
    Ok(())
}
