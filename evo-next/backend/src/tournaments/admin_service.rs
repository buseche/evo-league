//! Admin lifecycle operations. Each mutating call runs in one transaction that first locks the
//! tournament row, so concurrent admin actions on the same tournament serialize.
use sqlx::{MySqlConnection, MySqlPool, Transaction};

use super::detail;
use super::engine::{
    build_knockout, draw_groups, is_complete, round_robin, DrawMode, GroupQualifier,
};
use super::entries_input::EntryInput;
use super::entry_teams;
use super::errors::engine_error;
use super::input::ValidNewTournament;
use super::match_repo::{self, NewMatch};
use super::repo::{self, NewTournament};
use super::rows::{Status, TournamentRow};
use super::views::{DetailView, TournamentView};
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
            num_groups: v.num_groups,
            qualifiers_per_group: v.qualifiers_per_group,
            group_legs: v.group_legs,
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
async fn lock_in_status(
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

pub async fn delete(pool: &MySqlPool, id: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    lock_in_status(
        &mut tx,
        id,
        Status::Draft,
        "only draft tournaments can be deleted",
    )
    .await?;
    repo::delete_tournament(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn set_entries(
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
    let mut tx = pool.begin().await?;
    let t = lock_in_status(&mut tx, id, Status::Draft, "the draw was already made").await?;
    let entries = repo::list_entries(&mut tx, id).await?;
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
                home_entry_id: Some(f.home),
                away_entry_id: Some(f.away),
                winner_entry_id: None,
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn generate_knockout(pool: &MySqlPool, id: i64) -> Result<DetailView, AppError> {
    let mut tx = pool.begin().await?;
    let t = lock_in_status(
        &mut tx,
        id,
        Status::Groups,
        "the group stage is not running",
    )
    .await?;
    let entries = repo::list_entries(&mut tx, id).await?;
    let matches = match_repo::list_matches(&mut tx, id).await?;
    let pending = matches.iter().filter(|m| m.status != "played").count();
    if pending > 0 {
        return Err(AppError::Conflict(format!(
            "{pending} group matches are still pending"
        )));
    }
    let standings = detail::standings_by_group(&entries, &matches)
        .map_err(|e| AppError::Internal(format!("standings failed: {e}")))?;
    let qualifiers = qualifiers_from(&standings, t.qualifiers_per_group as usize);
    let bracket = build_knockout(&qualifiers).map_err(engine_error)?;
    for slot in bracket.rounds.iter().flatten() {
        match_repo::insert_match(
            &mut tx,
            &NewMatch {
                tournament_id: id,
                stage: "knockout",
                group_label: "",
                round: i64::from(slot.round),
                slot: i64::from(slot.slot),
                home_entry_id: slot.home,
                away_entry_id: slot.away,
                winner_entry_id: slot.winner,
            },
        )
        .await?;
    }
    let next = if is_complete(&bracket).is_some() {
        Status::Finished
    } else {
        Status::Knockout
    };
    repo::set_status(&mut tx, id, next.as_str()).await?;
    let out = detail::load(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

fn qualifiers_from(
    standings: &std::collections::BTreeMap<String, Vec<super::views::StandingView>>,
    per_group: usize,
) -> Vec<GroupQualifier> {
    let mut out = Vec::new();
    for (label, rows) in standings {
        let Some(group) = label.chars().next() else {
            continue;
        };
        for row in rows.iter().take(per_group) {
            out.push(GroupQualifier {
                group,
                position: row.position,
                entry: row.entry_id,
            });
        }
    }
    out
}
