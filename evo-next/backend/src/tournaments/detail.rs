//! Read model of a tournament: standings are derived on every read from the played group
//! matches (never stored), so a corrected score can never leave a stale table behind.
use std::collections::BTreeMap;

use sqlx::MySqlConnection;

use super::engine::{compute_standings, EngineError, EntryId, PlayedResult};
use super::rows::{EntryRow, MatchRow, Status};
use super::views::{DetailView, StandingView};
use super::{match_repo, repo, ties};
use crate::error::AppError;

/// Played results of one stage (and group, '' outside the group stage) as engine input.
pub fn entries_results(matches: &[MatchRow], stage: &str, label: &str) -> Vec<PlayedResult> {
    matches
        .iter()
        .filter(|m| m.stage == stage && m.group_label == label && m.status == "played")
        .filter_map(|m| {
            Some(PlayedResult {
                home: m.home_entry_id?,
                away: m.away_entry_id?,
                home_score: u32::try_from(m.home_score?).ok()?,
                away_score: u32::try_from(m.away_score?).ok()?,
            })
        })
        .collect()
}

pub fn group_results(matches: &[MatchRow], label: &str) -> Vec<PlayedResult> {
    entries_results(matches, "group", label)
}

pub fn standings_view(
    ids: &[EntryId],
    results: &[PlayedResult],
) -> Result<Vec<StandingView>, EngineError> {
    Ok(compute_standings(ids, results)?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Entries grouped by label (BTreeMap keeps A, B, C ... order); unlabeled entries are skipped.
pub fn entries_by_group(entries: &[EntryRow]) -> BTreeMap<String, Vec<EntryId>> {
    let mut map: BTreeMap<String, Vec<EntryId>> = BTreeMap::new();
    for e in entries {
        if let Some(label) = e.group_label.as_deref().filter(|g| !g.is_empty()) {
            map.entry(label.to_string()).or_default().push(e.id);
        }
    }
    map
}

pub fn standings_by_group(
    entries: &[EntryRow],
    matches: &[MatchRow],
) -> Result<BTreeMap<String, Vec<StandingView>>, EngineError> {
    let mut out = BTreeMap::new();
    for (label, ids) in entries_by_group(entries) {
        let rows = standings_view(&ids, &group_results(matches, &label))?;
        out.insert(label, rows);
    }
    Ok(out)
}

/// Winner of the last knockout round, only once the tournament is finished.
pub fn champion(status: &str, matches: &[MatchRow]) -> Option<i64> {
    if Status::parse(status) != Some(Status::Finished) {
        return None;
    }
    let last_round = matches
        .iter()
        .filter(|m| m.stage == "knockout")
        .map(|m| m.round)
        .max()?;
    matches
        .iter()
        .find(|m| m.stage == "knockout" && m.round == last_round && m.slot == 1)?
        .winner_entry_id
}

pub async fn load(conn: &mut MySqlConnection, id: i64) -> Result<DetailView, AppError> {
    let tournament = repo::find_tournament(conn, id)
        .await?
        .ok_or_else(|| AppError::NotFound("tournament not found".into()))?;
    let entries = repo::list_entries(conn, id).await?;
    let matches = match_repo::list_matches(conn, id).await?;
    let internal = |e: EngineError| AppError::Internal(format!("standings failed: {e}"));
    let standings = standings_by_group(&entries, &matches).map_err(internal)?;
    let final_table = ties::final_standings(&matches).map_err(internal)?;
    let ties = ties::knockout_ties(&matches);
    let third_place = ties::third_place_tie(&matches);
    let podium = ties::podium(&ties::Outcome {
        status: Status::parse(&tournament.status).unwrap_or(Status::Draft),
        final_format: &tournament.final_format,
        group_table: standings.values().next(),
        final_table: &final_table,
        ties: &ties,
        third_place: third_place.as_ref(),
    });
    Ok(DetailView {
        tournament: tournament.into(),
        entries: entries.into_iter().map(Into::into).collect(),
        matches: matches.into_iter().map(Into::into).collect(),
        standings,
        champion: podium.as_ref().and_then(|p| p.first),
        final_standings: final_table,
        ties,
        third_place,
        podium,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, group: Option<&str>) -> EntryRow {
        EntryRow {
            id,
            player_id: id,
            player_name: format!("p{id}"),
            group_label: group.map(String::from),
            seed: None,
            team_index: None,
            team_name: None,
            emblem_version: None,
        }
    }

    fn gm(home: i64, away: i64, score: Option<(i64, i64)>) -> MatchRow {
        MatchRow {
            id: 0,
            stage: "group".into(),
            group_label: "A".into(),
            round: 1,
            slot: 1,
            leg: 1,
            home_entry_id: Some(home),
            away_entry_id: Some(away),
            home_score: score.map(|s| s.0),
            away_score: score.map(|s| s.1),
            winner_entry_id: None,
            status: if score.is_some() { "played" } else { "pending" }.into(),
            source: None,
            played_at: None,
        }
    }

    #[test]
    fn standings_list_zero_game_entries_and_ignore_pending() {
        let entries = vec![
            entry(1, Some("A")),
            entry(2, Some("A")),
            entry(3, Some("A")),
        ];
        let matches = vec![gm(1, 2, Some((2, 0))), gm(1, 3, None)];
        let s = standings_by_group(&entries, &matches).unwrap();
        let rows = &s["A"];
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (rows[0].entry_id, rows[0].points, rows[0].position),
            (1, 3, 1)
        );
        assert_eq!(rows.iter().find(|r| r.entry_id == 3).unwrap().played, 0);
    }

    #[test]
    fn champion_requires_finished_status() {
        let mut final_m = gm(1, 2, Some((1, 0)));
        final_m.stage = "knockout".into();
        final_m.group_label = String::new();
        final_m.winner_entry_id = Some(1);
        assert_eq!(champion("knockout", std::slice::from_ref(&final_m)), None);
        assert_eq!(champion("finished", &[final_m]), Some(1));
    }
}
