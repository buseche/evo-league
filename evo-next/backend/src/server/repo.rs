use sqlx::MySqlPool;

/// Sixserver keeps a single row here; CAST decodes the legacy int/tinyint columns as i64.
#[derive(Debug, sqlx::FromRow)]
pub struct StatsRow {
    pub online_users: i64,
    pub maintenance: i64,
    pub season: i64,
}

pub async fn find_stats(pool: &MySqlPool) -> Result<Option<StatsRow>, sqlx::Error> {
    sqlx::query_as::<_, StatsRow>(
        "SELECT CAST(onlineUsers AS SIGNED) AS online_users, \
                CAST(maintenance AS SIGNED) AS maintenance, \
                CAST(season AS SIGNED) AS season \
         FROM six_stats LIMIT 1",
    )
    .fetch_optional(pool)
    .await
}
