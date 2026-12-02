//! Closes phase 1 and opens the configured final phase (final league, knockout) or finishes a
//! league-only tournament. One transaction under the tournament row lock, like every admin call.
use std::collections::BTreeMap;

use sqlx::{MySqlConnection, MySqlPool};

use super::admin_service::lock_in_status;
use super::bracket_state::leg_sides;
use super::detail;
use super::engine::{
    build_knockout, is_complete, round_robin, Bracket, FinalPhase, GroupQualifier,
};
use super::errors::engine_error;
use super::match_repo::{self, NewMatch};
use super::repo;
use super::rows::{EntryRow, MatchRow, Status};
use super::views::{DetailView, StandingView};
use crate::error::AppError;

pub async fn advance_to_final(pool: &MySqlPool, id: i64) -> Result<DetailView, AppError> {
    let mut tx = pool.begin().await?;
    let tournament = repo::find_tournament(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::NotFound("tournament not found".into()))?;
    if !tournament.group_stage {
        return Err(AppError::Conflict(
            "this tournament has no group stage to advance from".into(),
        ));
    }
    let t = lock_in_status(
        &mut tx,
        id,
        Status::Groups,
        "the group stage is not running",
    )
    .await?;
    let phase = t.final_phase()?;
    let entries = repo::list_entries(&mut tx, id).await?;
    let matches = match_repo::list_matches(&mut tx, id).await?;
    let pending = matches.iter().filter(|m| m.status != "played").count();
    if pending > 0 {
        return Err(AppError::Conflict(format!(
            "{pending} group matches are still pending"
        )));
    }
    let next = match phase {
        FinalPhase::None => Status::Finished,
        FinalPhase::League { legs } => {
            let qualifiers = phase_qualifiers(&entries, &matches, t.qualifiers_per_group)?;
            insert_final_league(&mut tx, id, &qualifiers, legs).await?;
            Status::FinalLeague
        }
        FinalPhase::Knockout {
            knockout_legs,
            final_legs,
            third_place,
        } => {
            let qualifiers = phase_qualifiers(&entries, &matches, t.qualifiers_per_group)?;
            if third_place && qualifiers.len() < 4 {
                return Err(AppError::Unprocessable(format!(
                    "a third-place match needs at least 4 qualifiers, only {} qualify",
                    qualifiers.len()
                )));
            }
            let bracket = build_knockout(&qualifiers).map_err(engine_error)?;
            let legs = KnockoutLegs {
                rounds: knockout_legs,
                final_round: final_legs,
            };
            insert_knockout(&mut tx, id, &bracket, legs, third_place).await?;
            if is_complete(&bracket).is_some() {
                Status::Finished
            } else {
                Status::Knockout
            }
        }
    };
    repo::set_status(&mut tx, id, next.as_str()).await?;
    let out = detail::load(&mut tx, id).await?;
    tx.commit().await?;
    Ok(out)
}

fn phase_qualifiers(
    entries: &[EntryRow],
    matches: &[MatchRow],
    per_group: i64,
) -> Result<Vec<GroupQualifier>, AppError> {
    let standings = detail::standings_by_group(entries, matches)
        .map_err(|e| AppError::Internal(format!("standings failed: {e}")))?;
    Ok(qualifiers_from(&standings, per_group as usize))
}

async fn insert_final_league(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    qualifiers: &[GroupQualifier],
    legs: u8,
) -> Result<(), AppError> {
    let ids: Vec<i64> = qualifiers.iter().map(|q| q.entry).collect();
    for f in round_robin(&ids, legs) {
        let m = NewMatch {
            round: i64::from(f.round),
            slot: i64::from(f.slot),
            home_entry_id: Some(f.home),
            away_entry_id: Some(f.away),
            ..NewMatch::blank(tournament_id, "final_league")
        };
        match_repo::insert_match(conn, &m).await?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct KnockoutLegs {
    pub rounds: u8,
    pub final_round: u8,
}

/// Writes one row per leg (home and away swapped on even legs). Byes are not expanded: the
/// pre-decided slot stays a single played row. The third-place slot starts without participants.
pub(super) async fn insert_knockout(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    bracket: &Bracket,
    legs: KnockoutLegs,
    third_place: bool,
) -> Result<(), AppError> {
    for slot in bracket.rounds.iter().flatten() {
        let is_final = slot.round as usize == bracket.rounds.len();
        let count = match (slot.winner.is_some(), is_final) {
            (true, _) => 1,
            (false, true) => legs.final_round,
            (false, false) => legs.rounds,
        };
        for leg in 1..=count {
            let (home, away) = leg_sides(i64::from(leg), slot.home, slot.away);
            let m = NewMatch {
                round: i64::from(slot.round),
                slot: i64::from(slot.slot),
                leg: i64::from(leg),
                home_entry_id: home,
                away_entry_id: away,
                winner_entry_id: slot.winner.filter(|_| leg == count),
                ..NewMatch::blank(tournament_id, "knockout")
            };
            match_repo::insert_match(conn, &m).await?;
        }
    }
    if third_place {
        match_repo::insert_match(conn, &NewMatch::blank(tournament_id, "third_place")).await?;
    }
    Ok(())
}

/// Top `per_group` of every group, with their final group position.
pub fn qualifiers_from(
    standings: &BTreeMap<String, Vec<StandingView>>,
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
