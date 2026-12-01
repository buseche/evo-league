//! The single write path for match results, shared by the admin endpoint and the auto-linker so
//! both obey identical rules (stage/status gates, winner decision, bracket advancement).
use sqlx::{MySqlConnection, MySqlPool};

use super::bracket_state::{bracket_from_rows, participant_changes};
use super::engine::{advance, is_complete, Side};
use super::errors::engine_error;
use super::input::ResultInput;
use super::match_repo::{self, ResultUpdate};
use super::repo;
use super::rows::{MatchRow, Status, TournamentRow};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Manual,
    Auto,
}

impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
        }
    }
}

/// Sixserver match backing an auto result: unique link plus when it was played (epoch UTC).
#[derive(Debug, Clone, Copy)]
pub struct SixLink {
    pub six_match_id: i64,
    pub played_epoch: i64,
}

pub struct RecordRequest {
    pub tournament_id: i64,
    pub match_id: i64,
    pub input: ResultInput,
    pub source: Source,
    pub link: Option<SixLink>,
}

pub async fn record_result(pool: &MySqlPool, req: &RecordRequest) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    let t = repo::lock_tournament(&mut tx, req.tournament_id)
        .await?
        .ok_or_else(|| AppError::NotFound("tournament not found".into()))?;
    let m = match_repo::find_match(&mut tx, req.tournament_id, req.match_id)
        .await?
        .ok_or_else(|| AppError::NotFound("match not found".into()))?;
    // An automatic result never replaces a played one; only an admin may correct a result.
    if req.source == Source::Auto && m.status == "played" {
        return Err(AppError::Conflict("match already has a result".into()));
    }
    let status = Status::parse(&t.status)
        .ok_or_else(|| AppError::Internal("unknown tournament status".into()))?;
    match m.stage.as_str() {
        "group" => apply_group(&mut tx, status, &m, req).await?,
        _ => apply_knockout(&mut tx, &t, status, &m, req).await?,
    }
    tx.commit().await?;
    Ok(())
}

fn update_for<'a>(req: &'a RecordRequest, winner: Option<i64>) -> ResultUpdate<'a> {
    ResultUpdate {
        match_id: req.match_id,
        home_score: i64::from(req.input.home_score),
        away_score: i64::from(req.input.away_score),
        winner_entry_id: winner,
        source: req.source.as_str(),
        six_match_id: req.link.map(|l| l.six_match_id),
        played_epoch: req.link.map(|l| l.played_epoch),
    }
}

async fn apply_group(
    conn: &mut MySqlConnection,
    status: Status,
    m: &MatchRow,
    req: &RecordRequest,
) -> Result<(), AppError> {
    if status != Status::Groups {
        return Err(AppError::Conflict(
            "group results can only be edited while the group stage is running".into(),
        ));
    }
    if m.home_entry_id.is_none() || m.away_entry_id.is_none() {
        return Err(AppError::Unprocessable("match has no participants".into()));
    }
    match_repo::write_result(conn, &update_for(req, None)).await?;
    Ok(())
}

/// Winner of a knockout tie: by score, or by the admin-declared penalties winner when level.
pub fn decide_winner(m: &MatchRow, input: &ResultInput) -> Result<i64, AppError> {
    let (Some(home), Some(away)) = (m.home_entry_id, m.away_entry_id) else {
        return Err(AppError::Unprocessable(
            "match does not have both participants yet".into(),
        ));
    };
    match input.home_score.cmp(&input.away_score) {
        std::cmp::Ordering::Greater => Ok(home),
        std::cmp::Ordering::Less => Ok(away),
        std::cmp::Ordering::Equal => match input.penalties_winner {
            Some(Side::Home) => Ok(home),
            Some(Side::Away) => Ok(away),
            None => Err(AppError::Unprocessable(
                "penaltiesWinner is required when a knockout score is tied".into(),
            )),
        },
    }
}

async fn apply_knockout(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    status: Status,
    m: &MatchRow,
    req: &RecordRequest,
) -> Result<(), AppError> {
    // A finished tournament still accepts corrections; WinnerLocked guards downstream rounds.
    if !matches!(status, Status::Knockout | Status::Finished) {
        return Err(AppError::Conflict(
            "the knockout stage has not started".into(),
        ));
    }
    let winner = decide_winner(m, &req.input)?;
    let rows: Vec<MatchRow> = match_repo::list_matches(conn, t.id)
        .await?
        .into_iter()
        .filter(|r| r.stage == "knockout")
        .collect();
    let before = bracket_from_rows(&rows)
        .ok_or_else(|| AppError::Internal("knockout bracket is inconsistent".into()))?;
    let mut after = before.clone();
    advance(&mut after, m.round as u32, m.slot as u32, winner).map_err(engine_error)?;
    match_repo::write_result(conn, &update_for(req, Some(winner))).await?;
    for change in participant_changes(&before, &after) {
        if let Some(row) = rows
            .iter()
            .find(|r| r.round == i64::from(change.round) && r.slot == i64::from(change.slot))
            .filter(|r| r.id != m.id)
        {
            match_repo::set_participants(conn, row.id, change.home, change.away).await?;
        }
    }
    if is_complete(&after).is_some() && status == Status::Knockout {
        repo::set_status(conn, t.id, Status::Finished.as_str()).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn km(home: Option<i64>, away: Option<i64>) -> MatchRow {
        MatchRow {
            id: 1,
            stage: "knockout".into(),
            group_label: String::new(),
            round: 1,
            slot: 1,
            home_entry_id: home,
            away_entry_id: away,
            home_score: None,
            away_score: None,
            winner_entry_id: None,
            status: "pending".into(),
            source: None,
            played_at: None,
        }
    }

    fn score(h: u32, a: u32, p: Option<Side>) -> ResultInput {
        ResultInput {
            home_score: h,
            away_score: a,
            penalties_winner: p,
        }
    }

    #[test]
    fn winner_by_score_ignores_penalties() {
        let m = km(Some(10), Some(20));
        assert_eq!(
            decide_winner(&m, &score(2, 1, Some(Side::Away))).unwrap(),
            10
        );
        assert_eq!(decide_winner(&m, &score(0, 3, None)).unwrap(), 20);
    }

    #[test]
    fn tie_needs_penalties_and_participants() {
        let m = km(Some(10), Some(20));
        assert!(decide_winner(&m, &score(1, 1, None)).is_err());
        assert_eq!(
            decide_winner(&m, &score(1, 1, Some(Side::Away))).unwrap(),
            20
        );
        assert!(decide_winner(&km(Some(10), None), &score(1, 0, None)).is_err());
    }
}
