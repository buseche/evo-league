//! Read-model pieces derived from match rows: knockout ties, the final-league table and the
//! podium. Like standings, nothing here is stored, so corrections never leave stale data.
use std::collections::BTreeSet;

use super::detail::{entries_results, standings_view};
use super::engine::EngineError;
use super::rows::{MatchRow, Status};
use super::views::{MatchView, PodiumView, StandingView, TieView};

/// Knockout bracket ties ordered by round then slot.
pub fn knockout_ties(matches: &[MatchRow]) -> Vec<TieView> {
    ties_of_stage(matches, "knockout")
}

/// The third-place match as a single-slot tie, when the tournament has one.
pub fn third_place_tie(matches: &[MatchRow]) -> Option<TieView> {
    ties_of_stage(matches, "third_place").into_iter().next()
}

fn ties_of_stage(matches: &[MatchRow], stage: &str) -> Vec<TieView> {
    let mut keys: Vec<(i64, i64)> = matches
        .iter()
        .filter(|m| m.stage == stage)
        .map(|m| (m.round, m.slot))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys.into_iter()
        .map(|(round, slot)| {
            let mut legs: Vec<&MatchRow> = matches
                .iter()
                .filter(|m| m.stage == stage && m.round == round && m.slot == slot)
                .collect();
            legs.sort_by_key(|m| m.leg);
            build_tie(round, slot, &legs)
        })
        .collect()
}

fn build_tie(round: i64, slot: i64, legs: &[&MatchRow]) -> TieView {
    let first = legs.first();
    let (home, away) = (
        first.and_then(|m| m.home_entry_id),
        first.and_then(|m| m.away_entry_id),
    );
    let goals_of = |side: Option<i64>| {
        let scored: Vec<i64> = legs
            .iter()
            .filter(|m| m.status == "played")
            .filter_map(|m| match (m.home_score, m.away_score) {
                (Some(h), _) if m.home_entry_id == side => Some(h),
                (_, Some(a)) if m.away_entry_id == side => Some(a),
                _ => None,
            })
            .collect();
        (!scored.is_empty()).then(|| scored.iter().sum())
    };
    TieView {
        round,
        slot,
        home_entry_id: home,
        away_entry_id: away,
        home_aggregate: goals_of(home),
        away_aggregate: goals_of(away),
        winner_entry_id: legs.last().and_then(|m| m.winner_entry_id),
        legs: legs.iter().map(|m| MatchView::from((*m).clone())).collect(),
    }
}

/// Table of the final round-robin; empty unless the tournament has one.
pub fn final_standings(matches: &[MatchRow]) -> Result<Vec<StandingView>, EngineError> {
    let ids: BTreeSet<i64> = matches
        .iter()
        .filter(|m| m.stage == "final_league")
        .flat_map(|m| [m.home_entry_id, m.away_entry_id])
        .flatten()
        .collect();
    let ids: Vec<i64> = ids.into_iter().collect();
    standings_view(&ids, &entries_results(matches, "final_league", ""))
}

/// Everything `podium` needs about a finished tournament.
pub struct Outcome<'a> {
    pub status: Status,
    pub final_format: &'a str,
    pub group_table: Option<&'a Vec<StandingView>>,
    pub final_table: &'a [StandingView],
    pub ties: &'a [TieView],
    pub third_place: Option<&'a TieView>,
}

pub fn podium(o: &Outcome<'_>) -> Option<PodiumView> {
    if o.status != Status::Finished {
        return None;
    }
    let table = |rows: &[StandingView]| PodiumView {
        first: rows.first().map(|r| r.entry_id),
        second: rows.get(1).map(|r| r.entry_id),
        third: rows.get(2).map(|r| r.entry_id),
    };
    match o.final_format {
        "none" => o.group_table.map(|rows| table(rows)),
        "league" => Some(table(o.final_table)),
        _ => {
            let fin = o.ties.last()?;
            let first = fin.winner_entry_id?;
            let second = [fin.home_entry_id, fin.away_entry_id]
                .into_iter()
                .flatten()
                .find(|e| *e != first);
            Some(PodiumView {
                first: Some(first),
                second,
                third: o.third_place.and_then(|t| t.winner_entry_id),
            })
        }
    }
}
