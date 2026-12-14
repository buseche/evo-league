use sqlx::{MySql, MySqlPool, QueryBuilder};

// Every numeric column is CAST to SIGNED so the legacy mix of int/bigint/tinyint (signed and
// unsigned) decodes uniformly as i64.

#[derive(Debug, sqlx::FromRow)]
pub struct ProfileRow {
    pub id: i64,
    pub name: String,
    pub rating: i64,
    pub points: i64,
    pub rank: i64,
    pub disconnects: i64,
    pub seconds_played: i64,
}

/// One row per (match, own profile). `played_on` arrives as epoch seconds because
/// UNIX_TIMESTAMP is independent of the session time zone for TIMESTAMP columns.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MatchRow {
    pub id: i64,
    pub played_at: i64,
    pub lobby_name: String,
    pub minutes: i64,
    pub score_home: i64,
    pub score_away: i64,
    pub profile_id: i64,
    pub profile_name: String,
    pub is_home: i64,
    pub points_diff: i64,
    pub rating_diff: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ParticipantRow {
    pub match_id: i64,
    pub is_home: i64,
    pub name: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct TeamRow {
    pub match_id: i64,
    pub home_team: Option<String>,
    pub away_team: Option<String>,
}

/// Final ('F') settings snapshot of a match as Sixserver recorded it. Values stay raw: the
/// server stores them as tinyint and only some enumerations are known.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SettingsRow {
    pub match_id: i64,
    pub duration_seconds: i64,
    pub match_time: i64,
    pub time_limit: i64,
    pub pauses: i64,
    pub condition: i64,
    pub injuries: i64,
    pub max_substitutions: i64,
    pub match_type_ex: i64,
    pub match_type_pk: i64,
    pub time_setting: i64,
    pub season: i64,
    pub weather: i64,
}

#[derive(Debug, Default, sqlx::FromRow)]
pub struct SummaryRow {
    pub played: i64,
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
    pub goals_for: i64,
    pub goals_against: i64,
}

pub async fn find_profiles(pool: &MySqlPool, user_id: i32) -> Result<Vec<ProfileRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(id AS SIGNED) AS id, name, \
         CAST(rating AS SIGNED) AS rating, CAST(points AS SIGNED) AS points, \
         CAST(`rank` AS SIGNED) AS `rank`, CAST(disconnects AS SIGNED) AS disconnects, \
         CAST(seconds_played AS SIGNED) AS seconds_played \
         FROM six_profiles WHERE user_id = ? AND deleted = 0 ORDER BY ordinal, id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

/// Keyset page of the user's matches, newest first. History keeps matches played with
/// profiles deleted later, so `deleted` is intentionally not filtered here.
pub async fn find_match_page(
    pool: &MySqlPool,
    user_id: i32,
    cursor: Option<i64>,
    fetch: i64,
) -> Result<Vec<MatchRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(sm.id AS SIGNED) AS id, \
         CAST(UNIX_TIMESTAMP(sm.played_on) AS SIGNED) AS played_at, \
         sm.lobbyName AS lobby_name, CAST(sm.minutes AS SIGNED) AS minutes, \
         CAST(sm.score_home AS SIGNED) AS score_home, CAST(sm.score_away AS SIGNED) AS score_away, \
         CAST(sp.id AS SIGNED) AS profile_id, sp.name AS profile_name, \
         CAST(smp.home AS SIGNED) AS is_home, \
         CAST(COALESCE(smp.pointsDiff, 0) AS SIGNED) AS points_diff, \
         CAST(COALESCE(smp.ratingDiff, 0) AS SIGNED) AS rating_diff \
         FROM six_matches_played smp \
         JOIN six_profiles sp ON sp.id = smp.profile_id AND sp.user_id = ? \
         JOIN six_matches sm ON sm.id = smp.match_id \
         WHERE (? IS NULL OR sm.id < ?) \
         ORDER BY sm.id DESC, smp.id DESC LIMIT ?",
    )
    .bind(user_id)
    .bind(cursor)
    .bind(cursor)
    .bind(fetch)
    .fetch_all(pool)
    .await
}

pub async fn find_participants(
    pool: &MySqlPool,
    match_ids: &[i64],
) -> Result<Vec<ParticipantRow>, sqlx::Error> {
    if match_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT CAST(smp.match_id AS SIGNED) AS match_id, CAST(smp.home AS SIGNED) AS is_home, \
         sp.name AS name FROM six_matches_played smp \
         JOIN six_profiles sp ON sp.id = smp.profile_id WHERE smp.match_id IN (",
    );
    push_id_list(&mut qb, match_ids);
    qb.push(") ORDER BY smp.match_id, smp.id");
    qb.build_query_as().fetch_all(pool).await
}

/// A patch hash may repeat in six_patches and a team may be unmapped, so callers must treat
/// the result as "first row per match wins" with NULL meaning unmapped.
pub async fn find_team_names(
    pool: &MySqlPool,
    match_ids: &[i64],
) -> Result<Vec<TeamRow>, sqlx::Error> {
    if match_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT CAST(sm.id AS SIGNED) AS match_id, wt1.NAME AS home_team, wt2.NAME AS away_team \
         FROM six_matches sm \
         LEFT JOIN six_patches sp1 ON sp1.hash = sm.hashHome AND sm.hashHome <> '' \
         LEFT JOIN six_teams st1 ON st1.patchId = sp1.id AND st1.sixTeamId = sm.team_id_home \
         LEFT JOIN weblm_teams wt1 ON wt1.ID = st1.ladderTeamId \
         LEFT JOIN six_patches sp2 ON sp2.hash = sm.hashAway AND sm.hashAway <> '' \
         LEFT JOIN six_teams st2 ON st2.patchId = sp2.id AND st2.sixTeamId = sm.team_id_away \
         LEFT JOIN weblm_teams wt2 ON wt2.ID = st2.ladderTeamId \
         WHERE sm.id IN (",
    );
    push_id_list(&mut qb, match_ids);
    qb.push(")");
    qb.build_query_as().fetch_all(pool).await
}

/// Only 'F' rows: 'U' snapshots are taken mid-game and may never be finalized. The table has
/// no unique key, so callers must treat the result as "first row per match wins".
pub async fn find_match_settings(
    pool: &MySqlPool,
    match_ids: &[i64],
) -> Result<Vec<SettingsRow>, sqlx::Error> {
    if match_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT CAST(matchId AS SIGNED) AS match_id, CAST(duration AS SIGNED) AS duration_seconds, \
         CAST(matchTime AS SIGNED) AS match_time, CAST(timeLimit AS SIGNED) AS time_limit, \
         CAST(numberOfPauses AS SIGNED) AS pauses, CAST(conditionSetting AS SIGNED) AS `condition`, \
         CAST(injuries AS SIGNED) AS injuries, \
         CAST(maxNoOfSubstitutions AS SIGNED) AS max_substitutions, \
         CAST(matchTypeEx AS SIGNED) AS match_type_ex, CAST(matchTypePk AS SIGNED) AS match_type_pk, \
         CAST(timeSetting AS SIGNED) AS time_setting, CAST(season AS SIGNED) AS season, \
         CAST(weather AS SIGNED) AS weather \
         FROM six_matches_info WHERE type = 'F' AND matchId IN (",
    );
    push_id_list(&mut qb, match_ids);
    qb.push(")");
    qb.build_query_as().fetch_all(pool).await
}

fn push_id_list(qb: &mut QueryBuilder<'_, MySql>, ids: &[i64]) {
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
}

pub async fn find_summary(pool: &MySqlPool, user_id: i32) -> Result<SummaryRow, sqlx::Error> {
    // gf/ga are resolved per participation row from the player's side of the score.
    sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) AS played, \
         CAST(COALESCE(SUM(t.gf > t.ga), 0) AS SIGNED) AS won, \
         CAST(COALESCE(SUM(t.gf = t.ga), 0) AS SIGNED) AS drawn, \
         CAST(COALESCE(SUM(t.gf < t.ga), 0) AS SIGNED) AS lost, \
         CAST(COALESCE(SUM(t.gf), 0) AS SIGNED) AS goals_for, \
         CAST(COALESCE(SUM(t.ga), 0) AS SIGNED) AS goals_against \
         FROM (SELECT IF(smp.home = 1, sm.score_home, sm.score_away) AS gf, \
                      IF(smp.home = 1, sm.score_away, sm.score_home) AS ga \
               FROM six_matches_played smp \
               JOIN six_profiles sp ON sp.id = smp.profile_id AND sp.user_id = ? \
               JOIN six_matches sm ON sm.id = smp.match_id) t",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
}
