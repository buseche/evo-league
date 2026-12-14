//! Tournament and entry persistence. Every function takes a bare connection so the same code
//! runs on a pooled connection or inside a transaction (`&mut *tx`).
use sqlx::MySqlConnection;

use super::engine::TournamentFormat;
use super::rows::{EntryRow, MyTournamentRow, PlayerHit, TournamentRow};

const TOURNAMENT_SELECT: &str = "SELECT CAST(t.id AS SIGNED) AS id, t.name AS name, \
     CAST(t.status AS CHAR) AS status, CAST(t.num_groups AS SIGNED) AS num_groups, \
     CAST(t.qualifiers_per_group AS SIGNED) AS qualifiers_per_group, \
     CAST(t.group_legs AS SIGNED) AS group_legs, \
     DATE_FORMAT(t.starts_at, '%Y-%m-%dT%H:%i:%sZ') AS starts_at, \
     (SELECT CAST(COUNT(*) AS SIGNED) FROM evo_tournament_entries e WHERE e.tournament_id = t.id) \
       AS entry_count, \
     CAST(t.patch_id AS SIGNED) AS patch_id, \
     (SELECT p.name FROM evo_patches p WHERE p.id = t.patch_id) AS patch_name, \
     CAST(t.final_format AS CHAR) AS final_format, CAST(t.knockout_legs AS SIGNED) AS knockout_legs, \
     CAST(t.final_legs AS SIGNED) AS final_legs, \
     CAST(t.final_league_legs AS SIGNED) AS final_league_legs, t.third_place <> 0 AS third_place, \
     t.group_stage <> 0 AS group_stage \
     FROM evo_tournaments t";

pub struct NewTournament<'a> {
    pub name: &'a str,
    pub format: TournamentFormat,
    pub starts_at_epoch: Option<i64>,
    pub patch_id: Option<i64>,
    pub created_by: i32,
}

/// DATETIME columns hold UTC: created_at is set explicitly because CURRENT_TIMESTAMP follows
/// the session time zone, and starts_at arrives as epoch seconds.
pub async fn insert_tournament(
    conn: &mut MySqlConnection,
    t: &NewTournament<'_>,
) -> Result<i64, sqlx::Error> {
    let p = t.format.phase1;
    let (kind, knockout_legs, final_legs, league_legs, third_place) =
        t.format.final_phase.columns();
    let res = sqlx::query(
        "INSERT INTO evo_tournaments (name, num_groups, qualifiers_per_group, group_legs, \
         final_format, knockout_legs, final_legs, final_league_legs, third_place, group_stage, \
         starts_at, patch_id, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
         IF(? IS NULL, NULL, DATE_ADD('1970-01-01 00:00:00', INTERVAL ? SECOND)), ?, ?, \
         UTC_TIMESTAMP())",
    )
    .bind(t.name)
    .bind(p.num_groups)
    .bind(p.qualifiers_per_group)
    .bind(p.legs)
    .bind(kind)
    .bind(knockout_legs)
    .bind(final_legs)
    .bind(league_legs)
    .bind(third_place)
    .bind(t.format.group_stage)
    .bind(t.starts_at_epoch)
    .bind(t.starts_at_epoch)
    .bind(t.patch_id)
    .bind(t.created_by)
    .execute(conn)
    .await?;
    Ok(res.last_insert_id() as i64)
}

pub async fn find_tournament(
    conn: &mut MySqlConnection,
    id: i64,
) -> Result<Option<TournamentRow>, sqlx::Error> {
    sqlx::query_as(&format!("{TOURNAMENT_SELECT} WHERE t.id = ?"))
        .bind(id)
        .fetch_optional(conn)
        .await
}

/// Row lock that serializes every read-modify-write on one tournament.
pub async fn lock_tournament(
    conn: &mut MySqlConnection,
    id: i64,
) -> Result<Option<TournamentRow>, sqlx::Error> {
    sqlx::query_as(&format!("{TOURNAMENT_SELECT} WHERE t.id = ? FOR UPDATE"))
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub async fn list_tournaments(
    conn: &mut MySqlConnection,
) -> Result<Vec<TournamentRow>, sqlx::Error> {
    sqlx::query_as(&format!("{TOURNAMENT_SELECT} ORDER BY t.id DESC"))
        .fetch_all(conn)
        .await
}

pub async fn list_my_tournaments(
    conn: &mut MySqlConnection,
    player_id: i32,
) -> Result<Vec<MyTournamentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(t.id AS SIGNED) AS id, t.name AS name, CAST(t.status AS CHAR) AS status, \
         e.group_label AS group_label, CAST(e.id AS SIGNED) AS my_entry_id \
         FROM evo_tournament_entries e JOIN evo_tournaments t ON t.id = e.tournament_id \
         WHERE e.player_id = ? ORDER BY t.id DESC",
    )
    .bind(player_id)
    .fetch_all(conn)
    .await
}

pub async fn delete_tournament(conn: &mut MySqlConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_tournaments WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn clear_group_labels(
    conn: &mut MySqlConnection,
    tournament_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_tournament_entries SET group_label = NULL WHERE tournament_id = ?")
        .bind(tournament_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn set_status(
    conn: &mut MySqlConnection,
    id: i64,
    status: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_tournaments SET status = ? WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn list_entries(
    conn: &mut MySqlConnection,
    tournament_id: i64,
) -> Result<Vec<EntryRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(e.id AS SIGNED) AS id, CAST(e.player_id AS SIGNED) AS player_id, \
         p.name AS player_name, e.group_label AS group_label, CAST(e.seed AS SIGNED) AS seed, \
         CAST(e.team_index AS SIGNED) AS team_index, pt.name AS team_name, \
         CAST(em.etag AS CHAR) AS emblem_version \
         FROM evo_tournament_entries e JOIN weblm_players p ON p.player_id = e.player_id \
         JOIN evo_tournaments t ON t.id = e.tournament_id \
         LEFT JOIN evo_patch_teams pt ON pt.patch_id = t.patch_id AND pt.team_index = e.team_index \
         LEFT JOIN evo_patch_emblems em ON em.patch_id = t.patch_id AND em.team_index = e.team_index \
         WHERE e.tournament_id = ? ORDER BY e.seed IS NULL, e.seed, e.id",
    )
    .bind(tournament_id)
    .fetch_all(conn)
    .await
}

pub async fn delete_entries(
    conn: &mut MySqlConnection,
    tournament_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_tournament_entries WHERE tournament_id = ?")
        .bind(tournament_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn insert_entry(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    player_id: i32,
    team_index: Option<i32>,
    seed: i64,
) -> Result<i64, sqlx::Error> {
    let res = sqlx::query(
        "INSERT INTO evo_tournament_entries (tournament_id, player_id, team_index, seed) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(tournament_id)
    .bind(player_id)
    .bind(team_index)
    .bind(seed)
    .execute(conn)
    .await?;
    Ok(res.last_insert_id() as i64)
}

pub async fn set_seed(
    conn: &mut MySqlConnection,
    entry_id: i64,
    seed: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_tournament_entries SET seed = ? WHERE id = ?")
        .bind(seed)
        .bind(entry_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn set_group_label(
    conn: &mut MySqlConnection,
    entry_id: i64,
    label: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_tournament_entries SET group_label = ? WHERE id = ?")
        .bind(label)
        .bind(entry_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Ids (among `ids`) that exist and are approved; callers diff against the request.
pub async fn approved_player_ids(
    conn: &mut MySqlConnection,
    ids: &[i32],
) -> Result<Vec<i32>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb: sqlx::QueryBuilder<sqlx::MySql> = sqlx::QueryBuilder::new(
        "SELECT player_id FROM weblm_players WHERE approved = 'yes' AND player_id IN (",
    );
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
    qb.push(")");
    let rows: Vec<(i32,)> = qb.build_query_as().fetch_all(conn).await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// `pattern` must already be a LIKE pattern with wildcards escaped by the caller.
pub async fn search_players(
    conn: &mut MySqlConnection,
    pattern: &str,
) -> Result<Vec<PlayerHit>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(player_id AS SIGNED) AS id, name FROM weblm_players \
         WHERE approved = 'yes' AND name LIKE ? ORDER BY name LIMIT 20",
    )
    .bind(pattern)
    .fetch_all(conn)
    .await
}
