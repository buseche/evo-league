//! evo_branding persistence (single row, id = 1). Writes are upserts so a manually deleted row
//! heals itself. Metadata reads never touch the blob column.
use sqlx::MySqlPool;

use super::views::{BrandingRow, LogoMeta};

pub async fn find_branding(pool: &MySqlPool) -> Result<Option<BrandingRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT site_name, CAST(logo_data IS NOT NULL AS SIGNED) AS has_logo, logo_etag \
         FROM evo_branding WHERE id = 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn find_logo_meta(pool: &MySqlPool) -> Result<Option<LogoMeta>, sqlx::Error> {
    sqlx::query_as(
        "SELECT logo_mime, logo_etag FROM evo_branding \
         WHERE id = 1 AND logo_data IS NOT NULL AND logo_mime IS NOT NULL \
         AND logo_etag IS NOT NULL",
    )
    .fetch_optional(pool)
    .await
}

pub async fn find_logo_data(pool: &MySqlPool) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let row: Option<(Option<Vec<u8>>,)> =
        sqlx::query_as("SELECT logo_data FROM evo_branding WHERE id = 1")
            .fetch_optional(pool)
            .await?;
    Ok(row.and_then(|r| r.0))
}

pub async fn set_logo(
    pool: &MySqlPool,
    mime: &str,
    data: &[u8],
    etag: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_branding (id, logo_mime, logo_data, logo_etag, updated_at) \
         VALUES (1, ?, ?, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE logo_mime = VALUES(logo_mime), logo_data = VALUES(logo_data), \
         logo_etag = VALUES(logo_etag), updated_at = VALUES(updated_at)",
    )
    .bind(mime)
    .bind(data)
    .bind(etag)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn clear_logo(pool: &MySqlPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE evo_branding SET logo_mime = NULL, logo_data = NULL, logo_etag = NULL, \
         updated_at = UTC_TIMESTAMP() WHERE id = 1",
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_site_name(pool: &MySqlPool, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evo_branding (id, site_name, updated_at) VALUES (1, ?, UTC_TIMESTAMP()) \
         ON DUPLICATE KEY UPDATE site_name = VALUES(site_name), updated_at = VALUES(updated_at)",
    )
    .bind(name)
    .execute(pool)
    .await?;
    Ok(())
}
