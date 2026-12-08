//! Profile use cases. Validation runs before any SQL; every write is keyed by the id taken
//! from the session, never from the request.
use sqlx::MySqlPool;

use super::avatar;
use super::input::{validate, ProfileBody, ProfileUpdate};
use super::repo::{self, ExtrasRow, PersonalRow, TeamRow};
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
    Ok(repo::find_team(pool, index).await?.map(pick_of))
}

fn pick_of(t: TeamRow) -> TeamPick {
    TeamPick {
        index: t.team_index,
        name: t.name,
        abbr: t.abbr,
    }
}

pub async fn list_teams(pool: &MySqlPool) -> Result<Vec<TeamPick>, AppError> {
    Ok(repo::list_teams(pool)
        .await?
        .into_iter()
        .map(pick_of)
        .collect())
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
        serial: p.serial.as_deref().map(super::serial::display),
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

/// Two writes without a shared transaction (InnoDB extras, MyISAM legacy row). The InnoDB row
/// goes first and the legacy row, which the legacy site displays, last: a failure in between
/// leaves only the less visible state changed, and retrying the same PUT is idempotent.
pub async fn update_profile(
    pool: &MySqlPool,
    id: i32,
    body: ProfileBody,
) -> Result<OwnerProfile, AppError> {
    let update = validate(body)?;
    ensure_teams_exist(pool, &update).await?;
    repo::find_personal(pool, id).await?.ok_or_else(not_found)?;
    repo::set_fav_teams(pool, id, update.fav_teams).await?;
    repo::update_personal(
        pool,
        id,
        &update.alias,
        &update.message,
        &update.nationality,
        &update.country,
    )
    .await?;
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

pub async fn avatar(pool: &MySqlPool, id: i32) -> Result<Avatar, AppError> {
    let row = repo::find_avatar(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("no avatar has been uploaded".into()))?;
    Ok(Avatar {
        mime: row.avatar_mime,
        etag: row.avatar_etag,
        data: row.avatar_data,
    })
}
