//! Admin lifecycle operations. Each mutating call runs in one transaction that first locks the
//! tournament row, so concurrent admin actions on the same tournament serialize.
use sqlx::{MySqlConnection, MySqlPool, Transaction};

use super::detail;
use super::engine::{draw_groups, round_robin, DrawMode};
use super::entries_input::EntryInput;
use super::entry_teams;
use super::errors::engine_error;
use super::input::ValidNewTournament;
use super::knockout_draw;
use super::match_repo::{self, NewMatch};
use super::repo::{self, NewTournament};
use super::rows::{Status, TournamentRow};
use super::views::{DetailView, TournamentView};
use crate::audit;
use crate::error::AppError;

type Tx<'a> = Transaction<'a, sqlx::MySql>;

pub async fn create(
    pool: &MySqlPool,
    admin_id: i32,
    v: &ValidNewTournament,
) -> Result<TournamentView, AppError> {
    let mut tx = pool.begin().await?;
    if let Some(patch_id) = v.patch_id {
        entry_teams::ensure_patch(&mut tx, patch_id).await?;
    }
    let id = repo::insert_tournament(
        &mut tx,
        &NewTournament {
            name: &v.name,
            format: v.format,
            starts_at_epoch: v.starts_at_epoch,
            patch_id: v.patch_id,
            created_by: admin_id,
        },
    )
    .await?;
    let row = repo::find_tournament(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("created tournament vanished".into()))?;
    tx.commit().await?;
    Ok(row.into())
}

/// Locks the tournament and checks it is in `expected` status (409 otherwise).
pub(super) async fn lock_in_status(
    tx: &mut Tx<'_>,
    id: i64,
    expected: Status,
    conflict: &str,
) -> Result<TournamentRow, AppError> {
    let t = repo::lock_tournament(tx, id)
        .await?
        .ok_or_else(|| AppError::NotFound("tournament not found".into()))?;
    if Status::parse(&t.status) != Some(expected) {
        return Err(AppError::Conflict(conflict.into()));
    }
    Ok(t)
}

/// Locks the tournament in any status (404 if missing).
async fn lock_any(tx: &mut Tx<'_>, id: i64) -> Result<TournamentRow, AppError> {
    repo::lock_tournament(tx, id)
        .await?
        .ok_or_else(|| AppError::NotFound("tournament not found".into()))
}

/// Dependent rows go with it through the evo_ foreign keys (ON DELETE CASCADE); the Sixserver
/// tables are only referenced by id, never deleted. The audit row is written in the same
/// transaction so a failed audit cannot leave an unrecorded deletion.
pub async fn delete(pool: &MySqlPool, admin_id: i32, id: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let t = lock_any(&mut tx, id).await?;
    repo::delete_tournament(&mut tx, id).await?;
    audit_change(&mut tx, admin_id, "tournament.delete", &t).await?;
    tx.commit().await?;
    Ok(())
}

/// Drops everything the draw generated (fixtures, ties, bracket, result links) but keeps the
/// configuration and the entries, so the admin can adjust participants and draw again.
pub async fn reset(pool: &MySqlPool, admin_id: i32, id: i64) -> Result<DetailView, AppError> {
    let mut tx = pool.begin().await?;
    let t = lock_any(&mut tx, id).await?;
    if Status::parse(&t.status) == Some(Status::Draft) {
        return Err(AppError::Conflict(
            "the tournament is already a draft".into(),
        ));
    }
    match_repo::delete_for_tournament(&mut tx, id).await?;
    repo::clear_group_labels(&mut tx, id).await?;
    repo::set_status(&mut tx, id, Status::Draft.as_str()).await?;
    audit_change(&mut tx, admin_id, "tournament.reset", &t).await?;
    let out = detail::load(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn audit_change(
    tx: &mut Tx<'_>,
    admin_id: i32,
    action: &str,
    t: &TournamentRow,
) -> Result<(), AppError> {
    let details = format!("#{} {} ({})", t.id, t.name, t.status);
    audit::record(&mut **tx, Some(admin_id), action, None, Some(&details)).await?;
    Ok(())
}

/// Replacing entries takes gap locks on the unique index, so concurrent replacements on
/// different tournaments can deadlock; the loser is retried.
pub async fn set_entries(
    pool: &MySqlPool,
    id: i64,
    inputs: &[EntryInput],
) -> Result<DetailView, AppError> {
    crate::db::retry_contended(|| set_entries_once(pool, id, inputs)).await
}

async fn set_entries_once(
    pool: &MySqlPool,
    id: i64,
    inputs: &[EntryInput],
) -> Result<DetailView, AppError> {
    let mut tx = pool.begin().await?;
    let t = lock_in_status(
        &mut tx,
        id,
        Status::Draft,
        "entries can only change while in draft",
    )
    .await?;
    let player_ids: Vec<i32> = inputs.iter().map(|e| e.player_id).collect();
    let approved = repo::approved_player_ids(&mut tx, &player_ids).await?;
    if approved.len() != player_ids.len() {
        return Err(AppError::Unprocessable(
            "every player must exist and be approved".into(),
        ));
    }
    if !t.group_stage && inputs.len() > knockout_draw::MAX_ENTRIES {
        return Err(AppError::Unprocessable(format!(
            "a knockout allows at most {} players",
            knockout_draw::MAX_ENTRIES
        )));
    }
    entry_teams::validate_teams(&mut tx, t.patch_id, inputs).await?;
    repo::delete_entries(&mut tx, id).await?;
    for (i, e) in inputs.iter().enumerate() {
        repo::insert_entry(&mut tx, id, e.player_id, e.team_index, i as i64 + 1).await?;
    }
    let out = detail::load(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

fn random_seed() -> Result<u64, AppError> {
    let mut buf = [0u8; 8];
    getrandom::fill(&mut buf).map_err(|e| AppError::Internal(format!("rng failed: {e}")))?;
    Ok(u64::from_le_bytes(buf))
}

pub async fn draw(pool: &MySqlPool, id: i64, mode: DrawMode) -> Result<DetailView, AppError> {
    crate::db::retry_contended(|| draw_once(pool, id, mode)).await
}

async fn draw_once(pool: &MySqlPool, id: i64, mode: DrawMode) -> Result<DetailView, AppError> {
    let mut tx = pool.begin().await?;
    let t = lock_in_status(&mut tx, id, Status::Draft, "the draw was already made").await?;
    let entries = repo::list_entries(&mut tx, id).await?;
    if !t.group_stage {
        knockout_draw::draw(&mut tx, &t, &entries, mode, random_seed()?).await?;
        let out = detail::load(&mut tx, id).await?;
        tx.commit().await?;
        return Ok(out);
    }
    if (entries.len() as i64) < t.num_groups * 2 {
        return Err(AppError::Unprocessable(format!(
            "{} groups need at least {} players",
            t.num_groups,
            t.num_groups * 2
        )));
    }
    let ids: Vec<i64> = entries.iter().map(|e| e.id).collect();
    let groups =
        draw_groups(&ids, t.num_groups as usize, mode, random_seed()?).map_err(engine_error)?;
    for g in &groups {
        let label = g.label.to_string();
        for entry in &g.entries {
            repo::set_group_label(&mut tx, *entry, &label).await?;
        }
        insert_group_fixtures(&mut tx, id, &label, &g.entries, t.group_legs as u8).await?;
    }
    repo::set_status(&mut tx, id, Status::Groups.as_str()).await?;
    let out = detail::load(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn insert_group_fixtures(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    label: &str,
    entries: &[i64],
    legs: u8,
) -> Result<(), AppError> {
    for f in round_robin(entries, legs) {
        match_repo::insert_match(
            conn,
            &NewMatch {
                tournament_id,
                stage: "group",
                group_label: label,
                round: i64::from(f.round),
                slot: i64::from(f.slot),
                leg: 1,
                home_entry_id: Some(f.home),
                away_entry_id: Some(f.away),
                winner_entry_id: None,
            },
        )
        .await?;
    }
    Ok(())
}
