//! The single write path for match results, shared by the admin endpoint and the auto-linker so
//! both obey identical rules (stage/status gates, winner decision, bracket advancement).
use sqlx::{MySqlConnection, MySqlPool};

use super::input::ResultInput;
use super::knockout_result::{apply_bracket, apply_third_place, decide_tie};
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
        "group" | "final_league" => apply_round_robin(&mut tx, &t, status, &m, req).await?,
        "third_place" => apply_third_place(&mut tx, &t, status, &m, req).await?,
        _ => apply_bracket(&mut tx, &t, status, &m, req).await?,
    }
    tx.commit().await?;
    Ok(())
}

impl RecordRequest {
    pub fn update_for(&self, winner: Option<i64>) -> ResultUpdate<'_> {
        ResultUpdate {
            match_id: self.match_id,
            home_score: i64::from(self.input.home_score),
            away_score: i64::from(self.input.away_score),
            winner_entry_id: winner,
            source: self.source.as_str(),
            six_match_id: self.link.map(|l| l.six_match_id),
            played_epoch: self.link.map(|l| l.played_epoch),
        }
    }
}

fn require_players(m: &MatchRow) -> Result<(), AppError> {
    if m.home_entry_id.is_none() || m.away_entry_id.is_none() {
        return Err(AppError::Unprocessable("match has no participants".into()));
    }
    Ok(())
}

/// Round-robin stages (phase 1, final league) store scores only; the table is derived on read.
async fn apply_round_robin(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    status: Status,
    m: &MatchRow,
    req: &RecordRequest,
) -> Result<(), AppError> {
    let (running, closes_tournament) = if m.stage == "group" {
        (Status::Groups, t.final_format == "none")
    } else {
        (Status::FinalLeague, true)
    };
    // Only a stage that can end the tournament keeps accepting corrections once finished.
    let editable = status == running || (status == Status::Finished && closes_tournament);
    if !editable {
        return Err(AppError::Conflict(
            "results can only be edited while their stage is running".into(),
        ));
    }
    require_players(m)?;
    match_repo::write_result(conn, &req.update_for(None)).await?;
    if status == running && closes_tournament {
        finish_if_stage_played(conn, t.id, &m.stage).await?;
    }
    Ok(())
}

async fn finish_if_stage_played(
    conn: &mut MySqlConnection,
    tournament_id: i64,
    stage: &str,
) -> Result<(), AppError> {
    let rows = match_repo::list_matches(conn, tournament_id).await?;
    if rows
        .iter()
        .filter(|r| r.stage == stage)
        .all(|r| r.status == "played")
    {
        repo::set_status(conn, tournament_id, Status::Finished.as_str()).await?;
    }
    Ok(())
}

/// Winner of a single-leg knockout match: by score, or by the admin-declared penalties winner
/// when level.
pub fn decide_winner(m: &MatchRow, input: &ResultInput) -> Result<i64, AppError> {
    decide_tie(&[m], m, input)?
        .ok_or_else(|| AppError::Internal("single-leg tie left undecided".into()))
}

#[cfg(test)]
mod tests {
    use super::super::engine::Side;
    use super::*;

    fn km(home: Option<i64>, away: Option<i64>) -> MatchRow {
        MatchRow {
            id: 1,
            stage: "knockout".into(),
            group_label: String::new(),
            round: 1,
            slot: 1,
            leg: 1,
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
