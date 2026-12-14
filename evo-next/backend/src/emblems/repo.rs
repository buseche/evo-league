//! evo_patch_emblems persistence. Metadata reads never touch the blob column.
use sqlx::MySqlPool;

use super::views::EmblemMeta;

pub async fn find_meta(
    pool: &MySqlPool,
    patch_id: i64,
    index: i64,
) -> Result<Option<EmblemMeta>, sqlx::Error> {
    sqlx::query_as(
        "SELECT content_type, CAST(etag AS CHAR) AS etag FROM evo_patch_emblems \
         WHERE patch_id = ? AND team_index = ?",
    )
    .bind(patch_id)
    .bind(index)
    .fetch_optional(pool)
    .await
}

pub async fn find_data(
    pool: &MySqlPool,
    patch_id: i64,
    index: i64,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let row: Option<(Vec<u8>,)> =
        sqlx::query_as("SELECT image FROM evo_patch_emblems WHERE patch_id = ? AND team_index = ?")
            .bind(patch_id)
            .bind(index)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| r.0))
}

pub async fn upsert(
    pool: &MySqlPool,
    patch_id: i64,
    index: i64,
    data: &[u8],
    etag: &str,
    source_url: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_patch_emblems \
         (patch_id, team_index, content_type, image, etag, source_url, fetched_at) \
         VALUES (?, ?, 'image/png', ?, ?, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE content_type = VALUES(content_type), image = VALUES(image), \
         etag = VALUES(etag), source_url = VALUES(source_url), fetched_at = VALUES(fetched_at)",
    )
    .bind(patch_id)
    .bind(index)
    .bind(data)
    .bind(etag)
    .bind(source_url)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &MySqlPool, patch_id: i64, index: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM evo_patch_emblems WHERE patch_id = ? AND team_index = ?")
        .bind(patch_id)
        .bind(index)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}
