//! Sixserver stats per profile: current-season record from the match tables plus all-time
//! totals (season + six_history), and the evo tournament record. Queries are batched by id.
use std::collections::HashMap;

use sqlx::{MySqlPool, QueryBuilder};

use super::stats::{StatLine, Tally};
use super::views::{SixProfileView, TournamentRecord};
use crate::error::AppError;
use crate::players::repo as players_repo;

#[derive(Debug, sqlx::FromRow)]
struct TallyRow {
    profile_id: i64,
    won: i64,
    drawn: i64,
    lost: i64,
    disconnects: i64,
}

impl TallyRow {
    fn tally(&self) -> Tally {
        Tally {
            won: self.won,
            drawn: self.drawn,
            lost: self.lost,
            disconnects: self.disconnects,
        }
    }
}

fn push_ids<'a>(qb: &mut QueryBuilder<'a, sqlx::MySql>, ids: &'a [i64]) {
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
}

/// Singles only (numParticipants = 2) in the season marked current in six_stats, like legacy
/// GetSixserverWins/Draws/Losses. Disconnects are not derivable from matches and come from the
/// profile row.
async fn season_records(pool: &MySqlPool, ids: &[i64]) -> Result<Vec<TallyRow>, sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "SELECT CAST(p.profile_id AS SIGNED) AS profile_id, \
         CAST(COALESCE(SUM((p.home = 1 AND m.score_home > m.score_away) \
           OR (p.home = 0 AND m.score_home < m.score_away)), 0) AS SIGNED) AS won, \
         CAST(COALESCE(SUM(m.score_home = m.score_away), 0) AS SIGNED) AS drawn, \
         CAST(COALESCE(SUM((p.home = 1 AND m.score_home < m.score_away) \
           OR (p.home = 0 AND m.score_home > m.score_away)), 0) AS SIGNED) AS lost, \
         CAST(0 AS SIGNED) AS disconnects \
         FROM six_matches_played p JOIN six_matches m ON m.id = p.match_id \
         WHERE m.season = (SELECT season FROM six_stats LIMIT 1) \
         AND m.numParticipants = 2 AND p.profile_id IN (",
    );
    push_ids(&mut qb, ids);
    qb.push(") GROUP BY p.profile_id");
    qb.build_query_as().fetch_all(pool).await
}

async fn history_records(pool: &MySqlPool, ids: &[i64]) -> Result<Vec<TallyRow>, sqlx::Error> {
    let mut qb = QueryBuilder::new(
        "SELECT CAST(profileId AS SIGNED) AS profile_id, \
         CAST(COALESCE(SUM(wins), 0) AS SIGNED) AS won, \
         CAST(COALESCE(SUM(draws), 0) AS SIGNED) AS drawn, \
         CAST(COALESCE(SUM(losses), 0) AS SIGNED) AS lost, \
         CAST(COALESCE(SUM(DC), 0) AS SIGNED) AS disconnects \
         FROM six_history WHERE profileId IN (",
    );
    push_ids(&mut qb, ids);
    qb.push(") GROUP BY profileId");
    qb.build_query_as().fetch_all(pool).await
}

fn by_profile(rows: Vec<TallyRow>) -> HashMap<i64, Tally> {
    rows.iter().map(|r| (r.profile_id, r.tally())).collect()
}

pub async fn six_profiles(pool: &MySqlPool, user_id: i32) -> Result<Vec<SixProfileView>, AppError> {
    let profiles = players_repo::find_profiles(pool, user_id).await?;
    if profiles.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = profiles.iter().map(|p| p.id).collect();
    let season = by_profile(season_records(pool, &ids).await?);
    let history = by_profile(history_records(pool, &ids).await?);
    Ok(profiles
        .into_iter()
        .map(|p| {
            let mut now = season.get(&p.id).copied().unwrap_or_default();
            now.disconnects = p.disconnects;
            let past = history.get(&p.id).copied().unwrap_or_default();
            SixProfileView {
                name: p.name,
                points: p.points,
                rating: p.rating,
                season: StatLine::from(now),
                total: StatLine::from(now.plus(past)),
            }
        })
        .collect())
}

#[derive(Debug, sqlx::FromRow)]
struct RecordRow {
    played: i64,
    won: i64,
    drawn: i64,
}

/// Result by regular score (penalties are not counted), for every played two-sided match of
/// the player in any tournament, legs included.
pub async fn tournament_record(
    pool: &MySqlPool,
    player_id: i32,
) -> Result<TournamentRecord, AppError> {
    let (entered,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM evo_tournament_entries WHERE player_id = ?",
    )
    .bind(player_id)
    .fetch_one(pool)
    .await?;
    let row: RecordRow = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) AS played, \
         CAST(COALESCE(SUM((e.id = m.home_entry_id AND m.home_score > m.away_score) \
           OR (e.id = m.away_entry_id AND m.away_score > m.home_score)), 0) AS SIGNED) AS won, \
         CAST(COALESCE(SUM(m.home_score = m.away_score), 0) AS SIGNED) AS drawn \
         FROM evo_tournament_matches m \
         JOIN evo_tournament_entries e ON e.id IN (m.home_entry_id, m.away_entry_id) \
         WHERE e.player_id = ? AND m.status = 'played' \
         AND m.home_score IS NOT NULL AND m.away_score IS NOT NULL \
         AND m.home_entry_id IS NOT NULL AND m.away_entry_id IS NOT NULL",
    )
    .bind(player_id)
    .fetch_one(pool)
    .await?;
    Ok(TournamentRecord {
        entered,
        played: row.played,
        won: row.won,
        drawn: row.drawn,
        lost: row.played - row.won - row.drawn,
    })
}
