//! Branding use cases. Validation happens before any SQL so bad uploads never reach the DB.
use sqlx::MySqlPool;

use super::input::{detect_image_mime, etag_of, validate_site_name, MAX_LOGO_BYTES};
use super::repo;
use super::views::{BrandingView, LogoMeta};
use crate::error::AppError;

pub struct Logo {
    pub mime: String,
    pub etag: String,
    pub data: Vec<u8>,
}

pub async fn get(pool: &MySqlPool) -> Result<BrandingView, AppError> {
    Ok(repo::find_branding(pool)
        .await?
        .map(BrandingView::from)
        .unwrap_or_default())
}

/// Metadata first, so a conditional request can be answered with 304 without reading the blob.
pub async fn logo_meta(pool: &MySqlPool) -> Result<LogoMeta, AppError> {
    repo::find_logo_meta(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("no logo has been uploaded".into()))
}

pub async fn logo_bytes(pool: &MySqlPool, meta: LogoMeta) -> Result<Logo, AppError> {
    let data = repo::find_logo_data(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("no logo has been uploaded".into()))?;
    Ok(Logo {
        mime: meta.logo_mime,
        etag: meta.logo_etag,
        data,
    })
}

pub async fn upload_logo(pool: &MySqlPool, bytes: &[u8]) -> Result<BrandingView, AppError> {
    if bytes.is_empty() {
        return Err(AppError::Unprocessable("the upload is empty".into()));
    }
    if bytes.len() > MAX_LOGO_BYTES {
        return Err(AppError::PayloadTooLarge("logo exceeds 1 MB".into()));
    }
    let mime = detect_image_mime(bytes)
        .ok_or_else(|| AppError::Unprocessable("logo must be a PNG, JPEG, GIF or WebP".into()))?;
    // A packet-size failure surfaces as a plain sqlx error: it becomes a generic 500, never a
    // panic, and the detail stays in the server log.
    repo::set_logo(pool, mime, bytes, &etag_of(bytes))
        .await
        .map_err(|e| AppError::Internal(format!("storing the logo failed: {e}")))?;
    get(pool).await
}

pub async fn delete_logo(pool: &MySqlPool) -> Result<(), AppError> {
    Ok(repo::clear_logo(pool).await?)
}

pub async fn rename(pool: &MySqlPool, raw: &str) -> Result<BrandingView, AppError> {
    let name = validate_site_name(raw)?;
    repo::set_site_name(pool, &name).await?;
    get(pool).await
}
