//! evo_guide (single row, id = 1) and evo_guide_images persistence. Metadata reads never touch
//! the blob column.
use sqlx::MySqlPool;

use super::views::{GuideRow, ImageMeta};

pub async fn find_guide(pool: &MySqlPool) -> Result<Option<GuideRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT title, body_md, DATE_FORMAT(updated_at, '%Y-%m-%dT%H:%i:%sZ') AS updated_at \
         FROM evo_guide WHERE id = 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn save_guide(pool: &MySqlPool, title: &str, body: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_guide (id, title, body_md, updated_at) VALUES (1, ?, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE title = VALUES(title), body_md = VALUES(body_md), \
         updated_at = VALUES(updated_at)",
    )
    .bind(title)
    .bind(body)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_image(
    pool: &MySqlPool,
    mime: &str,
    data: &[u8],
    etag: &str,
) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "INSERT INTO evo_guide_images (mime, data, etag, created_at) \
         VALUES (?, ?, ?, UTC_TIMESTAMP())",
    )
    .bind(mime)
    .bind(data)
    .bind(etag)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id())
}

pub async fn find_image_meta(pool: &MySqlPool, id: u64) -> Result<Option<ImageMeta>, sqlx::Error> {
    sqlx::query_as("SELECT mime, etag FROM evo_guide_images WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn find_image_data(pool: &MySqlPool, id: u64) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let row: Option<(Vec<u8>,)> = sqlx::query_as("SELECT data FROM evo_guide_images WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.0))
}
