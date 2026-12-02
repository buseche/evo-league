//! SQL for the auto-linker: pending fixtures to resolve and the Sixserver match that resolves one.
use sqlx::MySqlPool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PendingFixture {
    pub match_id: i64,
    pub tournament_id: i64,
    pub stage: String,
    pub leg: i64,
    /// Rows of this tie (1 outside two-legged knockout ties).
    pub legs_in_tie: i64,
    /// Goal difference, from this fixture's home entry, over the legs already played.
    pub prior_diff: Option<i64>,
    pub home_player: i64,
    pub away_player: i64,
    /// Lower bound for the game's `played_on` (epoch UTC): starts_at, else created_at.
    pub since_epoch: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SixCandidate {
    pub six_match_id: i64,
    pub score_home: i64,
    pub score_away: i64,
    pub played_epoch: i64,
    /// Whether the fixture's home player was the Sixserver home side.
    pub home_player_was_home: i64,
}

const SAME_TIE: &str = "x.tournament_id = m.tournament_id AND x.stage = m.stage \
     AND x.group_label = m.group_label AND x.`round` = m.`round` AND x.`slot` = m.`slot`";

/// Both entries known, tournament running and already started. A later leg is only offered once
/// every earlier leg has been played. DATETIME columns are UTC by convention (see
/// repo::insert_tournament), hence the TIMESTAMPDIFF against the epoch origin.
pub async fn pending_fixtures(pool: &MySqlPool) -> Result<Vec<PendingFixture>, sqlx::Error> {
    sqlx::query_as(&format!(
        "SELECT CAST(m.id AS SIGNED) AS match_id, CAST(m.tournament_id AS SIGNED) AS tournament_id, \
         CAST(m.stage AS CHAR) AS stage, CAST(m.leg AS SIGNED) AS leg, \
         (SELECT CAST(COUNT(*) AS SIGNED) FROM evo_tournament_matches x WHERE {SAME_TIE}) \
           AS legs_in_tie, \
         (SELECT CAST(SUM(IF(x.home_entry_id = m.home_entry_id, \
              CAST(x.home_score AS SIGNED) - CAST(x.away_score AS SIGNED), \
              CAST(x.away_score AS SIGNED) - CAST(x.home_score AS SIGNED))) AS SIGNED) \
            FROM evo_tournament_matches x WHERE {SAME_TIE} AND x.leg < m.leg \
              AND x.status = 'played') AS prior_diff, \
         CAST(h.player_id AS SIGNED) AS home_player, CAST(a.player_id AS SIGNED) AS away_player, \
         CAST(TIMESTAMPDIFF(SECOND, '1970-01-01 00:00:00', COALESCE(t.starts_at, t.created_at)) AS SIGNED) \
           AS since_epoch \
         FROM evo_tournament_matches m \
         JOIN evo_tournaments t ON t.id = m.tournament_id \
           AND t.status IN ('groups', 'final_league', 'knockout') \
         JOIN evo_tournament_entries h ON h.id = m.home_entry_id \
         JOIN evo_tournament_entries a ON a.id = m.away_entry_id \
         WHERE m.status = 'pending' AND (t.starts_at IS NULL OR t.starts_at <= UTC_TIMESTAMP()) \
           AND NOT EXISTS (SELECT 1 FROM evo_tournament_matches x WHERE {SAME_TIE} \
                           AND x.leg < m.leg AND x.status <> 'played') \
         ORDER BY m.tournament_id, m.stage, m.`round`, m.`slot`, m.leg"
    ))
    .fetch_all(pool)
    .await
}

/// Oldest unlinked 1v1 between the two players. numParticipants counts every player on both
/// sides (Sixserver data6._storeTxn), so 2 means one player per side; the explicit row count
/// guards against rows that disagree with that column. Oldest first; the caller picks the first
/// one the fixture accepts (draws can be unusable on knockout fixtures).
pub async fn find_candidates(
    pool: &MySqlPool,
    f: &PendingFixture,
) -> Result<Vec<SixCandidate>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(sm.id AS SIGNED) AS six_match_id, CAST(sm.score_home AS SIGNED) AS score_home, \
         CAST(sm.score_away AS SIGNED) AS score_away, \
         CAST(UNIX_TIMESTAMP(sm.played_on) AS SIGNED) AS played_epoch, \
         CAST(MAX(IF(sp.user_id = ?, smp.home, NULL)) AS SIGNED) AS home_player_was_home \
         FROM six_profiles sp \
         JOIN six_matches_played smp ON smp.profile_id = sp.id \
         JOIN six_matches sm ON sm.id = smp.match_id \
         WHERE sp.user_id IN (?, ?) AND sm.numParticipants = 2 \
           AND UNIX_TIMESTAMP(sm.played_on) >= ? \
           AND NOT EXISTS (SELECT 1 FROM evo_tournament_matches x WHERE x.six_match_id = sm.id) \
           AND (SELECT COUNT(*) FROM six_matches_played c WHERE c.match_id = sm.id) = 2 \
         GROUP BY sm.id \
         HAVING COUNT(DISTINCT sp.user_id) = 2 \
         ORDER BY sm.id",
    )
    .bind(f.home_player)
    .bind(f.home_player)
    .bind(f.away_player)
    .bind(f.since_epoch)
    .fetch_all(pool)
    .await
}
