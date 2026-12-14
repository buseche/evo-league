//! Guide use cases. Validation happens before any SQL so bad input never reaches the DB.
use sqlx::MySqlPool;

use super::input::{validate_body, validate_title, MAX_IMAGE_BYTES};
use super::repo;
use super::views::{GuideView, ImageMeta, ImageView};
use crate::branding::input::{detect_image_mime, etag_of};
use crate::error::AppError;

pub struct Image {
    pub mime: String,
    pub data: Vec<u8>,
}

pub async fn get(pool: &MySqlPool) -> Result<GuideView, AppError> {
    Ok(repo::find_guide(pool)
        .await?
        .map(GuideView::from)
        .unwrap_or_default())
}

pub async fn save(pool: &MySqlPool, title: &str, body: &str) -> Result<GuideView, AppError> {
    let title = validate_title(title)?;
    validate_body(body)?;
    repo::save_guide(pool, &title, body).await?;
    get(pool).await
}

pub async fn upload_image(pool: &MySqlPool, bytes: &[u8]) -> Result<ImageView, AppError> {
    if bytes.is_empty() {
        return Err(AppError::Unprocessable("the upload is empty".into()));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::PayloadTooLarge("image exceeds 2 MB".into()));
    }
    let mime = detect_image_mime(bytes)
        .ok_or_else(|| AppError::Unprocessable("image must be a PNG, JPEG, GIF or WebP".into()))?;
    let id = repo::insert_image(pool, mime, bytes, &etag_of(bytes))
        .await
        .map_err(|e| AppError::Internal(format!("storing the guide image failed: {e}")))?;
    Ok(ImageView {
        id,
        url: format!("/api/guide/images/{id}"),
    })
}

/// Metadata first, so a conditional request is answered with 304 without reading the blob.
pub async fn image_meta(pool: &MySqlPool, id: u64) -> Result<ImageMeta, AppError> {
    repo::find_image_meta(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("image not found".into()))
}

pub async fn image_bytes(pool: &MySqlPool, id: u64, meta: ImageMeta) -> Result<Image, AppError> {
    let data = repo::find_image_data(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("image not found".into()))?;
    Ok(Image {
        mime: meta.mime,
        data,
    })
}
