//! evo_tournament_matches persistence; same bare-connection convention as `repo`.
use sqlx::MySqlConnection;

use super::rows::MatchRow;

const MATCH_SELECT: &str = "SELECT CAST(id AS SIGNED) AS id, CAST(stage AS CHAR) AS stage, \
     group_label, CAST(`round` AS SIGNED) AS `round`, CAST(`slot` AS SIGNED) AS `slot`, CAST(leg AS SIGNED) AS leg, \
     CAST(home_entry_id AS SIGNED) AS home_entry_id, CAST(away_entry_id AS SIGNED) AS away_entry_id, \
     CAST(home_score AS SIGNED) AS home_score, CAST(away_score AS SIGNED) AS away_score, \
     CAST(winner_entry_id AS SIGNED) AS winner_entry_id, CAST(status AS CHAR) AS status, \
     CAST(source AS CHAR) AS source, \
     DATE_FORMAT(played_at, '%Y-%m-%dT%H:%i:%sZ') AS played_at \
     FROM evo_tournament_matches";

pub struct NewMatch<'a> {
    pub tournament_id: i64,
    pub stage: &'a str,
    pub group_label: &'a str,
    pub round: i64,
    pub slot: i64,
    pub leg: i64,
    pub home_entry_id: Option<i64>,
    pub away_entry_id: Option<i64>,
    /// Pre-decided winner (knockout byes); marks the row as played without scores.
    pub winner_entry_id: Option<i64>,
}

impl<'a> NewMatch<'a> {
    /// Round 1, slot 1, leg 1 with no participants; callers override what differs.
    pub fn blank(tournament_id: i64, stage: &'a str) -> Self {
        Self {
            tournament_id,
            stage,
            group_label: "",
            round: 1,
            slot: 1,
            leg: 1,
            home_entry_id: None,
            away_entry_id: None,
            winner_entry_id: None,
        }
    }
}

pub struct ResultUpdate<'a> {
    pub match_id: i64,
    pub home_score: i64,
    pub away_score: i64,
    pub winner_entry_id: Option<i64>,
    pub source: &'a str,
    pub six_match_id: Option<i64>,
    /// Epoch seconds (UTC) the game was played; None means "now".
    pub played_epoch: Option<i64>,
}

pub async fn list_matches(
    conn: &mut MySqlConnection,
    tournament_id: i64,
) -> Result<Vec<MatchRow>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{MATCH_SELECT} WHERE tournament_id = ? ORDER BY stage, group_label, `round`, `slot`, leg"
    ))
    .bind(tournament_id)
    .fetch_all(conn)
    .await
}

pub async fn find_match(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    match_id: i64,
) -> Result<Option<MatchRow>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{MATCH_SELECT} WHERE tournament_id = ? AND id = ?"
    ))
    .bind(tournament_id)
    .bind(match_id)
    .fetch_optional(conn)
    .await
}

pub async fn insert_match(conn: &mut MySqlConnection, m: &NewMatch<'_>) -> Result<(), sqlx::Error> {
    let played = m.winner_entry_id.is_some();
    sqlx::query(
        "INSERT INTO evo_tournament_matches (tournament_id, stage, group_label, `round`, `slot`, leg, \
         home_entry_id, away_entry_id, winner_entry_id, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(m.tournament_id)
    .bind(m.stage)
    .bind(m.group_label)
    .bind(m.round)
    .bind(m.slot)
    .bind(m.leg)
    .bind(m.home_entry_id)
    .bind(m.away_entry_id)
    .bind(m.winner_entry_id)
    .bind(if played { "played" } else { "pending" })
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn write_result(
    conn: &mut MySqlConnection,
    r: &ResultUpdate<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_tournament_matches SET home_score = ?, away_score = ?, winner_entry_id = ?, \
         status = 'played', source = ?, \
         six_match_id = COALESCE(?, six_match_id), \
         played_at = IF(? IS NULL, UTC_TIMESTAMP(), DATE_ADD('1970-01-01 00:00:00', INTERVAL ? SECOND)) \
         WHERE id = ?",
    )
    .bind(r.home_score)
    .bind(r.away_score)
    .bind(r.winner_entry_id)
    .bind(r.source)
    .bind(r.six_match_id)
    .bind(r.played_epoch)
    .bind(r.played_epoch)
    .bind(r.match_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Used when a winner advances (or is replaced) in a later bracket round.
pub async fn set_participants(
    conn: &mut MySqlConnection,
    match_id: i64,
    home: Option<i64>,
    away: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_tournament_matches SET home_entry_id = ?, away_entry_id = ? WHERE id = ?",
    )
    .bind(home)
    .bind(away)
    .bind(match_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Sets or clears the decided winner without touching the score (tie winners live on the last leg).
pub async fn set_winner(
    conn: &mut MySqlConnection,
    match_id: i64,
    winner: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_tournament_matches SET winner_entry_id = ? WHERE id = ?")
        .bind(winner)
        .bind(match_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Removes only evo_tournament_matches rows; six_match_id is a soft reference to the game
/// server's tables, which stay untouched.
pub async fn delete_for_tournament(
    conn: &mut MySqlConnection,
    tournament_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_tournament_matches WHERE tournament_id = ?")
        .bind(tournament_id)
        .execute(conn)
        .await?;
    Ok(())
}
