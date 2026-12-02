//! Profile use cases. Validation runs before any SQL; every write is keyed by the id taken
//! from the session, never from the request.
use sqlx::MySqlPool;

use super::avatar;
use super::input::{validate, ProfileBody, ProfileUpdate};
use super::repo::{self, ExtrasRow, PersonalRow};
use super::six;
use super::trophies;
use super::views::{avatar_url, AvatarState, OwnerProfile, PublicProfile, TeamPick};
use crate::error::AppError;

pub struct Avatar {
    pub mime: String,
    pub etag: String,
    pub data: Vec<u8>,
}

fn not_found() -> AppError {
    AppError::NotFound("player not found".into())
}

pub async fn public_profile(pool: &MySqlPool, id: i32) -> Result<PublicProfile, AppError> {
    let p = repo::find_personal(pool, id).await?.ok_or_else(not_found)?;
    Ok(PublicProfile {
        id: p.id,
        name: p.name,
        six_profiles: six::six_profiles(pool, id).await?,
        tournament_record: six::tournament_record(pool, id).await?,
    })
}

async fn team_pick(pool: &MySqlPool, index: Option<i64>) -> Result<Option<TeamPick>, AppError> {
    let Some(index) = index.and_then(|i| u32::try_from(i).ok()) else {
        return Ok(None);
    };
    Ok(repo::find_team(pool, index).await?.map(|t| TeamPick {
        index: t.team_index,
        name: t.name,
        abbr: t.abbr,
    }))
}

async fn assemble(
    pool: &MySqlPool,
    p: PersonalRow,
    x: ExtrasRow,
) -> Result<OwnerProfile, AppError> {
    let id = i32::try_from(p.id).map_err(|_| not_found())?;
    Ok(OwnerProfile {
        id: p.id,
        name: p.name,
        alias: p.alias,
        message: p.message,
        nationality: p.nationality,
        country: p.country,
        fav_teams: [
            team_pick(pool, x.fav_team_1).await?,
            team_pick(pool, x.fav_team_2).await?,
        ],
        avatar_url: avatar_url(x.avatar_etag.as_deref()),
        six_profiles: six::six_profiles(pool, id).await?,
        tournament_record: six::tournament_record(pool, id).await?,
        trophies: trophies::trophies(pool, id).await?,
        sanction: trophies::sanction(pool, id).await?,
    })
}

pub async fn owner_profile(pool: &MySqlPool, id: i32) -> Result<OwnerProfile, AppError> {
    let p = repo::find_personal(pool, id).await?.ok_or_else(not_found)?;
    let x = repo::find_extras(pool, id).await?;
    assemble(pool, p, x).await
}

async fn ensure_teams_exist(pool: &MySqlPool, update: &ProfileUpdate) -> Result<(), AppError> {
    for index in update.fav_teams.iter().flatten() {
        if repo::find_team(pool, *index).await?.is_none() {
            return Err(AppError::Unprocessable(format!(
                "team {index} does not exist in any patch"
            )));
        }
    }
    Ok(())
}

/// Two MyISAM/InnoDB writes without a shared transaction: the legacy row goes first so a
/// failure in between leaves the page consistent for the legacy site, and a retry is idempotent.
pub async fn update_profile(
    pool: &MySqlPool,
    id: i32,
    body: ProfileBody,
) -> Result<OwnerProfile, AppError> {
    let update = validate(body)?;
    ensure_teams_exist(pool, &update).await?;
    repo::find_personal(pool, id).await?.ok_or_else(not_found)?;
    repo::update_personal(
        pool,
        id,
        &update.alias,
        &update.message,
        &update.nationality,
        &update.country,
    )
    .await?;
    repo::set_fav_teams(pool, id, update.fav_teams).await?;
    owner_profile(pool, id).await
}

pub async fn upload_avatar(
    pool: &MySqlPool,
    id: i32,
    bytes: &[u8],
) -> Result<AvatarState, AppError> {
    let valid = avatar::validate(bytes)?;
    // A packet-size failure surfaces as a plain sqlx error: a generic 500, never a panic.
    repo::set_avatar(pool, id, valid.mime, valid.data, &valid.etag)
        .await
        .map_err(|e| AppError::Internal(format!("storing the avatar failed: {e}")))?;
    Ok(AvatarState {
        avatar_url: avatar_url(Some(&valid.etag)),
    })
}

pub async fn delete_avatar(pool: &MySqlPool, id: i32) -> Result<(), AppError> {
    Ok(repo::clear_avatar(pool, id).await?)
}

pub async fn avatar_meta(pool: &MySqlPool, id: i32) -> Result<repo::AvatarMeta, AppError> {
    repo::find_avatar_meta(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("no avatar has been uploaded".into()))
}

pub async fn avatar_bytes(
    pool: &MySqlPool,
    id: i32,
    meta: repo::AvatarMeta,
) -> Result<Avatar, AppError> {
    let data = repo::find_avatar_data(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("no avatar has been uploaded".into()))?;
    Ok(Avatar {
        mime: meta.avatar_mime,
        etag: meta.avatar_etag,
        data,
    })
}
