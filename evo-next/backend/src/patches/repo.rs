//! evo_patch* persistence. Every function takes a bare connection so the same code runs on a
//! pooled connection or inside a transaction.
use std::collections::HashSet;

use sqlx::{MySqlConnection, QueryBuilder};

use super::option_file::{ParsedPlayer, ParsedTeam};
use super::rows::{PatchRow, RenamedTeam, TeamRow};
use super::views::kind_str;

/// 500 rows x 5 binds stays far below MySQL's 65535 placeholder limit and max_allowed_packet.
const CHUNK: usize = 500;

const PATCH_SELECT: &str = "SELECT CAST(p.id AS SIGNED) AS id, p.name AS name, \
     p.six_patch_hash AS six_patch_hash, \
     DATE_FORMAT(p.imported_at, '%Y-%m-%dT%H:%i:%sZ') AS imported_at, \
     (SELECT CAST(COUNT(*) AS SIGNED) FROM evo_patch_teams t WHERE t.patch_id = p.id) \
       AS team_count, \
     (SELECT CAST(COUNT(*) AS SIGNED) FROM evo_patch_players pl WHERE pl.patch_id = p.id) \
       AS player_count \
     FROM evo_patches p";

const TEAM_SELECT: &str = "SELECT CAST(team_index AS SIGNED) AS team_index, name, abbr, \
     CAST(kind AS CHAR) AS kind, CAST(renamed AS SIGNED) AS renamed, \
     (SELECT CAST(e.etag AS CHAR) FROM evo_patch_emblems e \
       WHERE e.patch_id = evo_patch_teams.patch_id \
       AND e.team_index = evo_patch_teams.team_index) AS emblem_etag \
     FROM evo_patch_teams";

pub async fn list_patches(conn: &mut MySqlConnection) -> Result<Vec<PatchRow>, sqlx::Error> {
    sqlx::query_as(&format!("{PATCH_SELECT} ORDER BY p.id DESC"))
        .fetch_all(conn)
        .await
}

pub async fn find_patch(
    conn: &mut MySqlConnection,
    id: i64,
) -> Result<Option<PatchRow>, sqlx::Error> {
    sqlx::query_as(&format!("{PATCH_SELECT} WHERE p.id = ?"))
        .bind(id)
        .fetch_optional(conn)
        .await
}

/// Plain read on purpose: `FOR UPDATE` on a missing unique key takes a gap lock, and two
/// importers of different new names would deadlock. Callers lock the row by id afterwards.
pub async fn find_id_by_name(
    conn: &mut MySqlConnection,
    name: &str,
) -> Result<Option<i64>, sqlx::Error> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT CAST(id AS SIGNED) FROM evo_patches WHERE name = ?")
            .bind(name)
            .fetch_optional(conn)
            .await?;
    Ok(row.map(|r| r.0))
}

/// Exclusive row lock: serializes replace/delete and blocks entry writers (see `lock_shared`).
pub async fn lock_by_id(conn: &mut MySqlConnection, id: i64) -> Result<bool, sqlx::Error> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT CAST(id AS SIGNED) FROM evo_patches WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(conn)
            .await?;
    Ok(row.is_some())
}

/// Shared row lock taken by writers that reference a patch's teams, so a concurrent replace
/// cannot drop a team between validation and commit.
pub async fn lock_shared(conn: &mut MySqlConnection, id: i64) -> Result<bool, sqlx::Error> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT CAST(id AS SIGNED) FROM evo_patches WHERE id = ? LOCK IN SHARE MODE",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?;
    Ok(row.is_some())
}

pub async fn insert_patch(
    conn: &mut MySqlConnection,
    name: &str,
    hash: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let res = sqlx::query(
        "INSERT INTO evo_patches (name, six_patch_hash, imported_at) VALUES (?, ?, UTC_TIMESTAMP())",
    )
    .bind(name)
    .bind(hash)
    .execute(conn)
    .await?;
    Ok(res.last_insert_id() as i64)
}

pub async fn touch_patch(
    conn: &mut MySqlConnection,
    id: i64,
    name: &str,
    hash: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE evo_patches SET name = ?, six_patch_hash = ?, imported_at = UTC_TIMESTAMP() WHERE id = ?")
        .bind(name)
        .bind(hash)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn delete_children(conn: &mut MySqlConnection, id: i64) -> Result<(), sqlx::Error> {
    for table in ["evo_patch_players", "evo_patch_teams"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE patch_id = ?"))
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

pub async fn delete_patch(conn: &mut MySqlConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_patches WHERE id = ?")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn insert_teams(
    conn: &mut MySqlConnection,
    patch_id: i64,
    teams: &[ParsedTeam],
    renamed: &HashSet<u32>,
) -> Result<(), sqlx::Error> {
    for chunk in teams.chunks(CHUNK) {
        let mut qb: QueryBuilder<sqlx::MySql> = QueryBuilder::new(
            "INSERT INTO evo_patch_teams (patch_id, team_index, name, abbr, kind, renamed) ",
        );
        qb.push_values(chunk, |mut row, t| {
            row.push_bind(patch_id)
                .push_bind(t.index)
                .push_bind(&t.name)
                .push_bind(&t.abbr)
                .push_bind(kind_str(t.kind))
                .push_bind(renamed.contains(&t.index));
        });
        qb.build().execute(&mut *conn).await?;
    }
    Ok(())
}

pub async fn insert_players(
    conn: &mut MySqlConnection,
    patch_id: i64,
    players: &[ParsedPlayer],
) -> Result<(), sqlx::Error> {
    for chunk in players.chunks(CHUNK) {
        let mut qb: QueryBuilder<sqlx::MySql> = QueryBuilder::new(
            "INSERT INTO evo_patch_players (patch_id, player_index, name, shirt_name, team_index) ",
        );
        qb.push_values(chunk, |mut row, p| {
            row.push_bind(patch_id)
                .push_bind(p.index)
                .push_bind(&p.name)
                .push_bind(&p.shirt_name)
                .push_bind(p.team_index);
        });
        qb.build().execute(&mut *conn).await?;
    }
    Ok(())
}

/// Clubs first (ENUM order), then nationals, each by index.
pub async fn list_teams(
    conn: &mut MySqlConnection,
    patch_id: i64,
) -> Result<Vec<TeamRow>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{TEAM_SELECT} WHERE patch_id = ? ORDER BY kind, team_index"
    ))
    .bind(patch_id)
    .fetch_all(conn)
    .await
}

pub async fn tournaments_using(
    conn: &mut MySqlConnection,
    patch_id: i64,
) -> Result<i64, sqlx::Error> {
    let (n,): (i64,) =
        sqlx::query_as("SELECT CAST(COUNT(*) AS SIGNED) FROM evo_tournaments WHERE patch_id = ?")
            .bind(patch_id)
            .fetch_one(conn)
            .await?;
    Ok(n)
}

/// A team index still referenced by an entry of a tournament using this patch but absent from
/// the patch's teams (checked after the replacement rows are inserted).
pub async fn first_orphaned_team(
    conn: &mut MySqlConnection,
    patch_id: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT CAST(e.team_index AS SIGNED) FROM evo_tournament_entries e \
         JOIN evo_tournaments t ON t.id = e.tournament_id \
         WHERE t.patch_id = ? AND e.team_index IS NOT NULL AND NOT EXISTS ( \
           SELECT 1 FROM evo_patch_teams pt \
           WHERE pt.patch_id = t.patch_id AND pt.team_index = e.team_index) \
         ORDER BY e.team_index LIMIT 1",
    )
    .bind(patch_id)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| r.0))
}

/// Subset of `indexes` that exist as teams of the patch.
pub async fn existing_team_indexes(
    conn: &mut MySqlConnection,
    patch_id: i64,
    indexes: &[i32],
) -> Result<Vec<i64>, sqlx::Error> {
    if indexes.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb: QueryBuilder<sqlx::MySql> = QueryBuilder::new(
        "SELECT CAST(team_index AS SIGNED) FROM evo_patch_teams WHERE patch_id = ",
    );
    qb.push_bind(patch_id).push(" AND team_index IN (");
    let mut sep = qb.separated(", ");
    for i in indexes {
        sep.push_bind(*i);
    }
    qb.push(")");
    let rows: Vec<(i64,)> = qb.build_query_as().fetch_all(conn).await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn renamed_teams(
    conn: &mut MySqlConnection,
    patch_id: i64,
) -> Result<Vec<RenamedTeam>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(team_index AS SIGNED) AS team_index, name, abbr \
         FROM evo_patch_teams WHERE patch_id = ? AND renamed = 1",
    )
    .bind(patch_id)
    .fetch_all(conn)
    .await
}

pub async fn find_team(
    conn: &mut MySqlConnection,
    patch_id: i64,
    index: i64,
) -> Result<Option<TeamRow>, sqlx::Error> {
    sqlx::query_as(&format!(
        "{TEAM_SELECT} WHERE patch_id = ? AND team_index = ?"
    ))
    .bind(patch_id)
    .bind(index)
    .fetch_optional(conn)
    .await
}

pub async fn rename_team(
    conn: &mut MySqlConnection,
    patch_id: i64,
    index: i64,
    name: &str,
    abbr: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_patch_teams SET name = ?, abbr = ?, renamed = 1 \
         WHERE patch_id = ? AND team_index = ?",
    )
    .bind(name)
    .bind(abbr)
    .bind(patch_id)
    .bind(index)
    .execute(conn)
    .await?;
    Ok(())
}
