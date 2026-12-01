//! Patch use cases. Import/replace is one transaction behind an exclusive lock on the patch
//! row, so readers never observe a half-replaced patch and entry writers wait for the outcome.
use axum::body::Bytes;
use std::collections::{HashMap, HashSet};

use sqlx::{MySqlPool, Transaction};

use super::import::{parse_upload, validate_team_text, ImportFormat};
use super::input::ImportParams;
use super::option_file::OptionFileData;
use super::repo;
use super::rows::RenamedTeam;
use super::views::{PatchView, PreviewView, TeamView, PREVIEW_TEAM_LIMIT};
use crate::error::AppError;

type Tx<'a> = Transaction<'a, sqlx::MySql>;

async fn parse_blocking(format: ImportFormat, bytes: Bytes) -> Result<OptionFileData, AppError> {
    tokio::task::spawn_blocking(move || parse_upload(format, &bytes))
        .await
        .map_err(|e| AppError::Internal(format!("parse task failed: {e}")))?
}

pub async fn preview(format: ImportFormat, bytes: Bytes) -> Result<PreviewView, AppError> {
    let data = parse_blocking(format, bytes).await?;
    Ok(PreviewView {
        format: format.as_str().to_string(),
        team_count: data.teams.len(),
        player_count: data.players.len(),
        teams: data
            .teams
            .iter()
            .take(PREVIEW_TEAM_LIMIT)
            .map(Into::into)
            .collect(),
        warnings: data.warnings,
    })
}

pub async fn list(pool: &MySqlPool) -> Result<Vec<PatchView>, AppError> {
    let mut conn = pool.acquire().await?;
    let rows = repo::list_patches(&mut conn).await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn teams(pool: &MySqlPool, id: i64) -> Result<Vec<TeamView>, AppError> {
    let mut conn = pool.acquire().await?;
    if repo::find_patch(&mut conn, id).await?.is_none() {
        return Err(AppError::NotFound("patch not found".into()));
    }
    let rows = repo::list_teams(&mut conn, id).await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn delete(pool: &MySqlPool, id: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    if !repo::lock_by_id(&mut tx, id).await? {
        return Err(AppError::NotFound("patch not found".into()));
    }
    if repo::tournaments_using(&mut tx, id).await? > 0 {
        return Err(AppError::Conflict(
            "the patch is used by a tournament".into(),
        ));
    }
    repo::delete_patch(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

fn is_duplicate_name(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .is_some_and(|d| d.is_unique_violation())
}

/// Returns (id, replaced). A concurrent first import of the same name loses the unique-key
/// race and gets a retryable conflict instead of a 500.
async fn upsert_patch(tx: &mut Tx<'_>, p: &ImportParams) -> Result<(i64, bool), AppError> {
    let hash = p.six_patch_hash.as_deref();
    if let Some(id) = repo::find_id_by_name(tx, &p.name).await? {
        if !repo::lock_by_id(tx, id).await? {
            return Err(AppError::Conflict(
                "the patch changed during the import, retry".into(),
            ));
        }
        repo::touch_patch(tx, id, &p.name, hash).await?;
        return Ok((id, true));
    }
    match repo::insert_patch(tx, &p.name, hash).await {
        Ok(id) => Ok((id, false)),
        Err(e) if is_duplicate_name(&e) => Err(AppError::Conflict(
            "a patch with this name is being imported, retry".into(),
        )),
        Err(e) => Err(e.into()),
    }
}

/// Must run before the old rows are deleted: reads the manual renames and applies them to the new data,
/// so a re-import refreshes everything except what an admin corrected by hand.
async fn keep_renames(
    tx: &mut Tx<'_>,
    id: i64,
    replaced: bool,
    data: &mut OptionFileData,
) -> Result<HashSet<u32>, AppError> {
    if !replaced {
        return Ok(HashSet::new());
    }
    let renames: HashMap<i64, RenamedTeam> = repo::renamed_teams(tx, id)
        .await?
        .into_iter()
        .map(|r| (r.team_index, r))
        .collect();
    let mut kept = HashSet::new();
    for t in &mut data.teams {
        if let Some(r) = renames.get(&i64::from(t.index)) {
            t.name = r.name.clone();
            t.abbr = r.abbr.clone();
            kept.insert(t.index);
        }
    }
    Ok(kept)
}

/// An omitted `abbr` keeps the stored one; an explicit empty string clears it.
pub async fn rename_team(
    pool: &MySqlPool,
    patch_id: i64,
    index: i64,
    name: &str,
    abbr: Option<&str>,
) -> Result<TeamView, AppError> {
    let missing = || AppError::NotFound("team not found".into());
    let slot = u32::try_from(index).map_err(|_| missing())?;
    let mut tx = pool.begin().await?;
    if !repo::lock_by_id(&mut tx, patch_id).await? {
        return Err(AppError::NotFound("patch not found".into()));
    }
    let current = repo::find_team(&mut tx, patch_id, index)
        .await?
        .ok_or_else(missing)?;
    let (name, abbr) = validate_team_text(slot, name, abbr.unwrap_or(&current.abbr))?;
    repo::rename_team(&mut tx, patch_id, index, &name, &abbr).await?;
    let row = repo::find_team(&mut tx, patch_id, index)
        .await?
        .ok_or_else(missing)?;
    tx.commit().await?;
    Ok(row.into())
}

pub async fn import(
    pool: &MySqlPool,
    format: ImportFormat,
    params: &ImportParams,
    bytes: Bytes,
) -> Result<PatchView, AppError> {
    let mut data = parse_blocking(format, bytes).await?;
    let mut tx = pool.begin().await?;
    let (id, replaced) = upsert_patch(&mut tx, params).await?;
    let kept = keep_renames(&mut tx, id, replaced, &mut data).await?;
    if replaced {
        repo::delete_children(&mut tx, id).await?;
    }
    repo::insert_teams(&mut tx, id, &data.teams, &kept).await?;
    repo::insert_players(&mut tx, id, &data.players).await?;
    if replaced {
        if let Some(team) = repo::first_orphaned_team(&mut tx, id).await? {
            // Dropping the transaction rolls the replacement back.
            return Err(AppError::Conflict(format!(
                "team {team} is used by a tournament entry and is missing from the new data"
            )));
        }
    }
    let view = repo::find_patch(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("imported patch vanished".into()))?;
    tx.commit().await?;
    Ok(view.into())
}
