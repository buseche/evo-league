//! Result rules for knockout ties (one row per leg) and the third-place match. The bracket only
//! advances once a tie is resolved: single leg by score, two legs by aggregate, level by penalties.
use sqlx::MySqlConnection;

use super::bracket_state::{bracket_from_rows, leg_sides, participant_changes};
use super::engine::{advance, resolve_tie, third_place_from, Bracket, LegScore, Side};
use super::errors::engine_error;
use super::input::ResultInput;
use super::match_repo;
use super::repo;
use super::result_service::RecordRequest;
use super::rows::{MatchRow, Status, TournamentRow};
use super::ties;
use crate::error::AppError;

fn require_running(status: Status) -> Result<(), AppError> {
    // A finished tournament still accepts corrections; the locks below guard later rounds.
    if matches!(status, Status::Knockout | Status::Finished) {
        return Ok(());
    }
    Err(AppError::Conflict(
        "the knockout stage has not started".into(),
    ))
}

fn played_score(row: &MatchRow) -> Option<LegScore> {
    if row.status != "played" {
        return None;
    }
    Some(LegScore {
        home: row.home_entry_id?,
        away: row.away_entry_id?,
        home_goals: u32::try_from(row.home_score?).ok()?,
        away_goals: u32::try_from(row.away_score?).ok()?,
    })
}

/// Outcome of the tie `m` belongs to once `input` is applied to `m`. `Ok(None)` while another
/// leg is still unplayed; a level aggregate without penalties is a 422.
pub fn decide_tie(
    tie: &[&MatchRow],
    m: &MatchRow,
    input: &ResultInput,
) -> Result<Option<i64>, AppError> {
    let (Some(home), Some(away)) = (m.home_entry_id, m.away_entry_id) else {
        return Err(AppError::Unprocessable(
            "match does not have both participants yet".into(),
        ));
    };
    let penalties = input.penalties_winner.map(|side| match side {
        Side::Home => home,
        Side::Away => away,
    });
    let mut legs = Vec::with_capacity(tie.len());
    for row in tie {
        if row.id == m.id {
            legs.push(LegScore {
                home,
                away,
                home_goals: input.home_score,
                away_goals: input.away_score,
            });
        } else if let Some(leg) = played_score(row) {
            legs.push(leg);
        } else {
            return Ok(None);
        }
    }
    resolve_tie(&legs, penalties).map(Some).ok_or_else(|| {
        AppError::Unprocessable("penaltiesWinner is required when a knockout score is tied".into())
    })
}

pub async fn apply_third_place(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    status: Status,
    m: &MatchRow,
    req: &RecordRequest,
) -> Result<(), AppError> {
    require_running(status)?;
    let winner = decide_tie(&[m], m, &req.input)?;
    match_repo::write_result(conn, &req.update_for(winner)).await?;
    finish_if_decided(conn, t, status).await
}

pub async fn apply_bracket(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    status: Status,
    m: &MatchRow,
    req: &RecordRequest,
) -> Result<(), AppError> {
    require_running(status)?;
    let all = match_repo::list_matches(conn, t.id).await?;
    let rows: Vec<MatchRow> = all
        .iter()
        .filter(|r| r.stage == "knockout")
        .cloned()
        .collect();
    let mut tie: Vec<&MatchRow> = rows
        .iter()
        .filter(|r| r.round == m.round && r.slot == m.slot)
        .collect();
    tie.sort_by_key(|r| r.leg);
    let last_leg = tie.last().map(|r| r.id).unwrap_or(m.id);
    let Some(winner) = decide_tie(&tie, m, &req.input)? else {
        match_repo::write_result(conn, &req.update_for(None)).await?;
        return Ok(());
    };
    let before = bracket_from_rows(&rows)
        .ok_or_else(|| AppError::Internal("knockout bracket is inconsistent".into()))?;
    let mut after = before.clone();
    advance(&mut after, m.round as u32, m.slot as u32, winner).map_err(engine_error)?;
    let moves = next_round_moves(&rows, &before, &after)?;
    let third = third_place_move(&all, &after)?;
    match_repo::write_result(conn, &req.update_for((m.id == last_leg).then_some(winner))).await?;
    if m.id != last_leg {
        match_repo::set_winner(conn, last_leg, Some(winner)).await?;
    }
    for (id, home, away) in moves.into_iter().chain(third) {
        match_repo::set_participants(conn, id, home, away).await?;
    }
    finish_if_decided(conn, t, status).await
}

type Move = (i64, Option<i64>, Option<i64>);

/// New sides for every leg row of the slots the winner moved into. A slot that already has a
/// played leg cannot change sides: that would invalidate a recorded result.
fn next_round_moves(
    rows: &[MatchRow],
    before: &Bracket,
    after: &Bracket,
) -> Result<Vec<Move>, AppError> {
    let mut out = Vec::new();
    for change in participant_changes(before, after) {
        for row in rows
            .iter()
            .filter(|r| r.round == i64::from(change.round) && r.slot == i64::from(change.slot))
        {
            if row.status == "played" {
                return Err(AppError::Conflict(
                    "the winner cannot change because the next match is already decided".into(),
                ));
            }
            let (home, away) = leg_sides(row.leg, change.home, change.away);
            out.push((row.id, home, away));
        }
    }
    Ok(out)
}

/// Third-place sides follow the semi-final losers; a played third-place match is locked.
fn third_place_move(all: &[MatchRow], after: &Bracket) -> Result<Option<Move>, AppError> {
    let (Some(row), Some((a, b))) = (
        all.iter().find(|r| r.stage == "third_place"),
        third_place_from(after),
    ) else {
        return Ok(None);
    };
    if (row.home_entry_id, row.away_entry_id) == (Some(a), Some(b)) {
        return Ok(None);
    }
    if row.status == "played" {
        return Err(AppError::Conflict(
            "the third-place match is already decided".into(),
        ));
    }
    Ok(Some((row.id, Some(a), Some(b))))
}

/// Finishes the tournament once the final (and the third-place match, when played) is decided.
async fn finish_if_decided(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    status: Status,
) -> Result<(), AppError> {
    if status != Status::Knockout {
        return Ok(());
    }
    let rows = match_repo::list_matches(conn, t.id).await?;
    let final_decided = ties::knockout_ties(&rows)
        .last()
        .is_some_and(|f| f.winner_entry_id.is_some());
    let third_decided =
        !t.third_place || ties::third_place_tie(&rows).is_some_and(|f| f.winner_entry_id.is_some());
    if final_decided && third_decided {
        repo::set_status(conn, t.id, Status::Finished.as_str()).await?;
    }
    Ok(())
}
